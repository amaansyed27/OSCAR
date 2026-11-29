//! OSCAR Search: OSCAR's own web search engine, with no key. It asks several open sources at once and merges
//! their answers by reciprocal rank fusion (the way SearXNG ranks), so a page that several
//! sources agree on rises to the top. Ideas from SearXNG (AGPL) and ddgs (MIT); no code copied.
//!
//! Everything runs inside OSCAR: no Docker, no Python, no key. SearXNG is an optional extra.
//! Sources: DuckDuckGo's HTML page (its Lite page when that one is busy) and Brave's results
//! page, both read like a browser would; Wikipedia's API, Marginalia's
//! shared "public" key, the owner's own SearXNG, and Hacker News and arXiv when a question
//! looks technical or research-shaped. A source that fails or is busy is skipped and rests.
use super::{network, Platform};
use crate::text::{re, truncate};
use anyhow::{anyhow, Result};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tokio_util::sync::CancellationToken;

/// Every open source, in the order the Search page lists them.
pub const SOURCES: [&str; 7] = ["duckduckgo", "brave", "wikipedia", "marginalia", "searxng", "hn", "arxiv"];
/// On unless the owner turns one off. SearXNG joins once its address is set.
pub const DEFAULT: &str = "duckduckgo,brave,wikipedia,marginalia,hn,arxiv";

struct Hit {
    url: String,
    title: String,
    content: String,
    date: Option<String>,
}

/// What each source did last, for the Search page. In memory: it resets when OSCAR restarts.
#[derive(Clone, Default)]
struct Health {
    ok: bool,
    count: usize,
    ms: u128,
    at: i64,
    note: String,
    rest_until: Option<Instant>,
    last_call: Option<Instant>,
}
static HEALTH: Mutex<Option<HashMap<&'static str, Health>>> = Mutex::new(None);
fn health<T>(f: impl FnOnce(&mut HashMap<&'static str, Health>) -> T) -> T {
    f(HEALTH.lock().unwrap().get_or_insert_with(HashMap::new))
}

/// Polite gaps between calls to one source, and how long a busy source rests.
fn gap(source: &str) -> Duration {
    Duration::from_millis(match source {
        "duckduckgo" => 1500,
        "brave" => 2000,
        "arxiv" => 3000,
        "marginalia" => 1000,
        _ => 200,
    })
}
fn rest(source: &str) -> Duration {
    Duration::from_secs(if matches!(source, "duckduckgo" | "brave") { 600 } else { 120 })
}
/// How much each source's ranking counts in the merge.
fn weight(source: &str) -> f64 {
    match source {
        "searxng" => 1.2,
        "duckduckgo" | "brave" => 1.0,
        "wikipedia" | "arxiv" => 0.9,
        "hn" => 0.8,
        _ => 0.7,
    }
}

/// The sources the owner has on. SearXNG counts only once it has an address.
pub fn enabled(platform: &Platform) -> Vec<&'static str> {
    let s = platform.store().settings();
    let on: Vec<&str> = s.oscar_sources.split(',').map(str::trim).collect();
    SOURCES.into_iter().filter(|id| on.contains(id) && (*id != "searxng" || !s.searxng_url.is_empty())).collect()
}
/// OSCAR Search can run: something is on, and this isn't a hermetic test run.
pub fn available(platform: &Platform) -> bool {
    !platform.is_fixture() && !enabled(platform).is_empty()
}

/// Hacker News and arXiv join only when the question looks like theirs.
fn route(query: &str, on: &[&'static str]) -> Vec<&'static str> {
    let techy = re(r"(?i)\b(code|coding|programming|rust|python|javascript|typescript|api|sdk|library|framework|startup|open.?source|github|linux|database|llm|ai|gpu|compiler|software|hacker news|show hn)\b").is_match(query);
    let research = re(r"(?i)\b(paper|papers|research|study|studies|arxiv|preprint|theorem|algorithm|model|models|neural|transformer|physics|quantum|math|mathematics|survey|benchmark)\b").is_match(query);
    on.iter().copied().filter(|s| match *s {
        "hn" => techy,
        "arxiv" => research,
        _ => true,
    }).collect()
}

/// One OSCAR Search, merged into Tavily's shape. `time_range` is "d" or "w".
pub async fn search(platform: &Platform, query: &str, time_range: Option<&str>, cancel: &CancellationToken) -> Result<Value> {
    let searx = platform.store().settings().searxng_url;
    let asked = route(query, &enabled(platform));
    let jobs = asked.iter().map(|&source| {
        let searx = searx.clone();
        async move {
            if let Some(until) = health(|h| h.get(source).and_then(|x| x.rest_until)) {
                if Instant::now() < until {
                    return (source, Err(anyhow!("resting after being busy")));
                }
            }
            // Reserve this source's next slot so parallel queries queue politely.
            let wait = health(|h| {
                let e = h.entry(source).or_default();
                let next = e.last_call.map_or(Instant::now(), |l| (l + gap(source)).max(Instant::now()));
                e.last_call = Some(next);
                next.saturating_duration_since(Instant::now())
            });
            tokio::select! {_ = cancel.cancelled() => return (source, Err(anyhow!("Stopped"))), _ = tokio::time::sleep(wait) => {}}
            let started = Instant::now();
            let found = tokio::select! {
                _ = cancel.cancelled() => Err(anyhow!("Stopped")),
                r = tokio::time::timeout(Duration::from_secs(8), fetch(source, query, time_range, &searx)) => r.unwrap_or_else(|_| Err(anyhow!("took too long"))),
            };
            health(|h| {
                let e = h.entry(source).or_default();
                e.ms = started.elapsed().as_millis();
                e.at = chrono::Utc::now().timestamp();
                match &found {
                    Ok(hits) => (e.ok, e.count, e.note) = (true, hits.len(), String::new()),
                    Err(err) => {
                        (e.ok, e.count, e.note) = (false, 0, err.to_string());
                        if err.to_string().starts_with("busy") {
                            e.rest_until = Some(Instant::now() + rest(source));
                        }
                    }
                }
            });
            (source, found)
        }
    });
    let answers = futures_util::future::join_all(jobs).await;
    if cancel.is_cancelled() {
        return Err(anyhow!("Stopped"));
    }
    let skipped: Vec<Value> = answers.iter().filter_map(|(s, r)| r.as_ref().err().map(|e| json!({"source": s, "why": e.to_string()}))).collect();
    let lists: Vec<(&str, Vec<Hit>)> = answers.into_iter().filter_map(|(s, r)| r.ok().map(|h| (s, h))).collect();
    if lists.iter().all(|(_, h)| h.is_empty()) {
        let why: Vec<String> = skipped.iter().map(|s| format!("{} {}", s["source"].as_str().unwrap_or(""), s["why"].as_str().unwrap_or(""))).collect();
        return Err(anyhow!("No open source found anything{}. Try again in a minute, or add a search key in Settings → Search.", if why.is_empty() { String::new() } else { format!(" ({})", why.join("; ")) }));
    }
    let mut merged = fuse(lists);
    merged.truncate(6);
    Ok(json!({"results": merged, "skipped": skipped}))
}

/// Reciprocal rank fusion: each source adds weight / (60 + rank) to a page, so agreement wins.
/// Pages are the same when their address is, ignoring scheme, "www.", a trailing slash and
/// tracking parameters. The fullest excerpt and any real date are kept.
fn fuse(lists: Vec<(&str, Vec<Hit>)>) -> Vec<Value> {
    struct Row { hit: Hit, score: f64, via: Vec<String> }
    let mut rows: Vec<Row> = vec![];
    let mut index: HashMap<String, usize> = HashMap::new();
    for (source, hits) in lists {
        for (rank, hit) in hits.into_iter().enumerate() {
            let Some(key) = same_page(&hit.url) else { continue };
            let add = weight(source) / (60. + rank as f64 + 1.);
            match index.get(&key) {
                Some(&i) => {
                    let row = &mut rows[i];
                    row.score += add;
                    if !row.via.iter().any(|v| v == source) {
                        row.via.push(source.into());
                    }
                    if hit.content.len() > row.hit.content.len() {
                        row.hit.content = hit.content;
                    }
                    if row.hit.date.is_none() {
                        row.hit.date = hit.date;
                    }
                }
                None => {
                    index.insert(key, rows.len());
                    rows.push(Row { hit, score: add, via: vec![source.into()] });
                }
            }
        }
    }
    rows.sort_by(|a, b| b.score.total_cmp(&a.score));
    let top = rows.first().map_or(1., |r| r.score);
    rows.into_iter()
        .map(|r| json!({"url": r.hit.url, "title": r.hit.title, "content": r.hit.content, "published_date": r.hit.date, "score": (r.score / top * 100.).round() / 100., "via": r.via}))
        .collect()
}
fn same_page(raw: &str) -> Option<String> {
    let u = reqwest::Url::parse(raw).ok()?;
    if !matches!(u.scheme(), "http" | "https") {
        return None;
    }
    let host = u.host_str()?.trim_start_matches("www.").to_lowercase();
    // One arXiv paper is one page, whatever version or format the link names.
    if host == "arxiv.org" {
        let id = re(r"^/(?:abs|pdf)/([^/]+?)(?:v\d+)?(?:\.pdf)?$").captures(u.path()).map(|c| c[1].to_owned());
        if let Some(id) = id {
            return Some(format!("arxiv.org/abs/{id}?"));
        }
    }
    let query: Vec<String> = u.query_pairs().filter(|(k, _)| !k.starts_with("utm_") && k != "ref").map(|(k, v)| format!("{k}={v}")).collect();
    Some(format!("{host}{}?{}", u.path().trim_end_matches('/'), query.join("&")))
}

/// A SearXNG address the owner may set: their own on this computer (loopback over HTTP is
/// fine), or a public HTTPS instance. No credentials, query or fragment.
pub fn searxng_base(raw: &str) -> Result<reqwest::Url> {
    let url = reqwest::Url::parse(raw.trim()).map_err(|_| anyhow!("Enter a SearXNG address like http://localhost:8888."))?;
    let local = matches!(url.host_str(), Some("127.0.0.1" | "localhost" | "[::1]"));
    if !url.username().is_empty() || url.password().is_some() || url.query().is_some() || url.fragment().is_some() {
        return Err(anyhow!("A SearXNG address has no password, query or fragment."));
    }
    if local && matches!(url.scheme(), "http" | "https") {
        return Ok(url);
    }
    network::cloud_url(raw.trim()).map_err(|_| anyhow!("SearXNG must run on this computer (localhost) or at a public HTTPS address."))
}
async fn client(base: &str) -> Result<reqwest::Client> {
    let url = reqwest::Url::parse(base)?;
    if matches!(url.host_str(), Some("127.0.0.1" | "localhost" | "[::1]")) {
        // The one loopback exception: the owner's own SearXNG, at the address they set.
        searxng_base(base)?;
        return Ok(reqwest::Client::builder().no_proxy().redirect(reqwest::redirect::Policy::none()).timeout(Duration::from_secs(8)).build()?);
    }
    network::client_for(base).await
}

const BROWSER: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0 Safari/537.36";
const POLITE: &str = "OSCAR/0.5 (personal assistant; OSCAR Search)";

async fn fetch(source: &str, query: &str, time_range: Option<&str>, searx: &str) -> Result<Vec<Hit>> {
    let request = match source {
        "duckduckgo" => {
            let base = "https://html.duckduckgo.com/html/";
            let mut form = vec![("q", query.to_owned())];
            if let Some(r) = time_range {
                form.push(("df", r.into()));
            }
            let main = read(source, client(base).await?.post(base).header("User-Agent", BROWSER).form(&form)).await;
            // The Lite page is a separate door; use it when the main one is busy or empty.
            return match main {
                Ok(h) if !h.is_empty() => Ok(h),
                other => {
                    let lite = "https://lite.duckduckgo.com/lite/";
                    let mut params = vec![("q", query)];
                    if let Some(r) = time_range {
                        params.push(("df", r));
                    }
                    let request = client(lite).await?.get(reqwest::Url::parse_with_params(lite, params)?).header("User-Agent", BROWSER);
                    match read("duckduckgo-lite", request).await {
                        Ok(h) if !h.is_empty() => Ok(h),
                        _ => other,
                    }
                }
            };
        }
        "brave" => {
            let base = "https://search.brave.com/search";
            let mut params = vec![("q", query), ("source", "web")];
            if let Some(r) = time_range {
                params.push(("tf", if r == "d" { "pd" } else { "pw" }));
            }
            client(base).await?.get(reqwest::Url::parse_with_params(base, params)?).header("User-Agent", BROWSER).header("Accept-Language", "en-US,en;q=0.9")
        }
        "wikipedia" => {
            let base = "https://en.wikipedia.org/w/api.php";
            let params = [("action", "query"), ("list", "search"), ("srsearch", query), ("srlimit", "4"), ("format", "json"), ("utf8", "1")];
            client(base).await?.get(reqwest::Url::parse_with_params(base, params)?).header("User-Agent", POLITE)
        }
        "marginalia" => {
            let base = "https://api2.marginalia-search.com/search";
            client(base).await?.get(reqwest::Url::parse_with_params(base, [("query", query), ("count", "5")])?).header("API-Key", "public").header("User-Agent", POLITE)
        }
        "hn" => {
            let base = "https://hn.algolia.com/api/v1/search";
            client(base).await?.get(reqwest::Url::parse_with_params(base, [("query", query), ("tags", "story"), ("hitsPerPage", "4")])?)
        }
        "arxiv" => {
            let base = "https://export.arxiv.org/api/query";
            let words: Vec<String> = crate::text::terms(query).into_iter().filter(|w| w.len() > 2 && !re(r"^(paper|papers|research|study|studies|arxiv|preprint|latest|recent|best|about|what|how|the|and|for|with)$").is_match(w)).take(3).map(|w| format!("all:{w}")).collect();
            if words.is_empty() {
                return Ok(vec![]);
            }
            let q = words.join(" AND ");
            client(base).await?.get(reqwest::Url::parse_with_params(base, [("search_query", q.as_str()), ("max_results", "4")])?).header("User-Agent", POLITE)
        }
        "searxng" => {
            let base = searxng_base(searx)?;
            let url = base.join("search")?;
            let mut params = vec![("q", query), ("format", "json")];
            if let Some(r) = time_range {
                params.push(("time_range", if r == "d" { "day" } else { "week" }));
            }
            let url = reqwest::Url::parse_with_params(url.as_str(), params)?;
            let c = client(base.as_str()).await?;
            return read(source, c.get(url).header("User-Agent", POLITE)).await;
        }
        _ => return Err(anyhow!("unknown source")),
    };
    read(source, request).await
}
async fn read(source: &str, request: reqwest::RequestBuilder) -> Result<Vec<Hit>> {
    let response = request.send().await.map_err(|_| anyhow!("could not be reached"))?;
    let status = response.status().as_u16();
    // DuckDuckGo answers 202 with a challenge page when it wants a pause.
    if matches!(status, 202 | 403 | 429 | 503) {
        return Err(anyhow!("busy (HTTP {status})"));
    }
    if !(200..300).contains(&status) {
        return Err(anyhow!("HTTP {status}"));
    }
    let body = String::from_utf8_lossy(&network::bounded(response, 1_500_000).await?).into_owned();
    let hits = parse(source, &body)?;
    // Brave and DuckDuckGo can answer 200 with a captcha page: that's busy, not "no results".
    if hits.is_empty() && body.to_ascii_lowercase().contains("captcha") {
        return Err(anyhow!("busy (captcha)"));
    }
    Ok(hits)
}

fn parse(source: &str, body: &str) -> Result<Vec<Hit>> {
    let js = || serde_json::from_str::<Value>(body).map_err(|_| anyhow!("answered in an unexpected shape"));
    let st = |v: &Value, k: &str| v[k].as_str().unwrap_or("").to_owned();
    let list = |v: &Value| v.as_array().cloned().unwrap_or_default();
    Ok(match source {
        "duckduckgo" => duckduckgo(body),
        "duckduckgo-lite" => duckduckgo_lite(body),
        "brave" => brave(body),
        "wikipedia" => list(&js()?["query"]["search"]).iter().map(|r| {
            let title = st(r, "title");
            Hit { url: format!("https://en.wikipedia.org/wiki/{}", title.replace(' ', "_")), content: clean(&st(r, "snippet")), title: format!("{title} — Wikipedia"), date: None }
        }).collect(),
        "marginalia" => list(&js()?["results"]).iter().map(|r| Hit { url: st(r, "url"), title: st(r, "title"), content: clean(&st(r, "description")), date: None }).collect(),
        "hn" => list(&js()?["hits"]).iter().map(|r| {
            let item = format!("https://news.ycombinator.com/item?id={}", st(r, "objectID"));
            let url = r["url"].as_str().filter(|u| !u.is_empty()).map_or(item.clone(), String::from);
            let text = clean(&st(r, "story_text"));
            let about = format!("{} points and {} comments on Hacker News ({item}).", r["points"].as_i64().unwrap_or(0), r["num_comments"].as_i64().unwrap_or(0));
            Hit { url, title: st(r, "title"), content: if text.is_empty() { about } else { truncate(&text, 600) }, date: r["created_at"].as_str().map(String::from) }
        }).collect(),
        "arxiv" => re(r"(?s)<entry>(.*?)</entry>").captures_iter(body).map(|c| {
            let e = &c[1];
            let tag = |t: &str| re(&format!(r"(?s)<{t}>(.*?)</{t}>")).captures(e).map(|m| clean(&m[1])).unwrap_or_default();
            Hit { url: tag("id").replace("http://", "https://"), title: tag("title"), content: truncate(&tag("summary"), 900), date: Some(tag("published")).filter(|d| !d.is_empty()) }
        }).collect(),
        "searxng" => list(&js()?["results"]).iter().map(|r| Hit { url: st(r, "url"), title: st(r, "title"), content: clean(&st(r, "content")), date: r["publishedDate"].as_str().map(String::from) }).collect(),
        _ => vec![],
    })
}

/// DuckDuckGo's HTML results: each title link, with the snippet that links to the same page.
/// Ads and DuckDuckGo's own redirect wrapper are unwrapped or dropped.
fn duckduckgo(html: &str) -> Vec<Hit> {
    let snippets: HashMap<String, String> = re(r#"(?s)class="result__snippet"[^>]*href="([^"]+)"[^>]*>(.*?)</a>"#)
        .captures_iter(html)
        .map(|c| (real_url(&c[1]), clean(&c[2])))
        .collect();
    re(r#"(?s)class="result__a"[^>]*href="([^"]+)"[^>]*>(.*?)</a>"#)
        .captures_iter(html)
        .filter(|c| !c[1].contains("duckduckgo.com/y.js") && !c[1].contains("ad_domain"))
        .map(|c| {
            let url = real_url(&c[1]);
            Hit { content: snippets.get(&url).cloned().unwrap_or_default(), title: clean(&c[2]), url, date: None }
        })
        .filter(|h| h.url.starts_with("http"))
        .take(8)
        .collect()
}
fn duckduckgo_lite(html: &str) -> Vec<Hit> {
    let snippets: Vec<String> = re(r#"(?s)<td class='result-snippet'>(.*?)</td>"#).captures_iter(html).map(|c| clean(&c[1])).collect();
    re(r#"(?s)<a[^>]*href="([^"]+)"[^>]*class='result-link'>(.*?)</a>"#)
        .captures_iter(html)
        .enumerate()
        .map(|(i, c)| Hit { url: real_url(&c[1]), title: clean(&c[2]), content: snippets.get(i).cloned().unwrap_or_default(), date: None })
        .filter(|h| h.url.starts_with("http") && !h.url.contains("duckduckgo.com/y.js"))
        .take(8)
        .collect()
}
/// Brave's results page carries its results as data in the page. A result whose link is
/// Brave's own redirect is rebuilt from its address parts; one shortened with "…" is skipped.
fn brave(html: &str) -> Vec<Hit> {
    let unjs = |s: &str| {
        let s = re(r"\\u([0-9a-fA-F]{4})").replace_all(s, |c: &regex::Captures| u32::from_str_radix(&c[1], 16).ok().and_then(char::from_u32).map(String::from).unwrap_or_default());
        s.replace("\\\"", "\"").replace("\\/", "/")
    };
    let starts: Vec<regex::Captures> = re(r#"title:"((?:[^"\\]|\\.)*)",url:"((?:[^"\\]|\\.)*)""#).captures_iter(html).collect();
    let mut seen = std::collections::HashSet::new();
    let mut hits = vec![];
    for (i, c) in starts.iter().enumerate() {
        let from = c.get(0).unwrap().end();
        let to = starts.get(i + 1).map_or(html.len(), |n| n.get(0).unwrap().start()).min(from + 4000);
        let rest = html.get(from..to).unwrap_or("");
        let mut url = unjs(&c[2]);
        if url.starts_with("/go/") {
            let Some(m) = re(r#"meta_url:\{scheme:"(\w+)",netloc:"([^"]+)",hostname:"[^"]*",favicon:[^,]*,path:"([^"]*)""#).captures(rest) else { continue };
            let path = unjs(&m[3]);
            if path.contains('…') || path.contains("...") {
                continue;
            }
            let parts: Vec<&str> = path.split('›').map(str::trim).filter(|p| !p.is_empty()).collect();
            url = format!("{}://{}/{}", &m[1], &m[2], parts.join("/"));
        }
        if !url.starts_with("http") || url.contains("brave.com/") || !seen.insert(url.clone()) {
            continue;
        }
        let description = re(r#"description:"((?:[^"\\]|\\.)*)""#).captures(rest).map(|d| clean(&unjs(&d[1]))).unwrap_or_default();
        let date = re(r#"page_age:"([^"]+)""#).captures(rest).map(|d| d[1].to_owned());
        hits.push(Hit { url, title: clean(&unjs(&c[1])), content: description, date });
        if hits.len() == 8 {
            break;
        }
    }
    hits
}
fn real_url(href: &str) -> String {
    let href = decode(href);
    if href.contains("duckduckgo.com/l/?") {
        let full = if href.starts_with("//") { format!("https:{href}") } else { href.clone() };
        if let Ok(u) = reqwest::Url::parse(&full) {
            if let Some((_, v)) = u.query_pairs().find(|(k, _)| k == "uddg") {
                return v.into_owned();
            }
        }
    }
    href
}
/// Tags out, entities decoded, whitespace folded.
fn clean(s: &str) -> String {
    let s = re(r"(?s)<[^>]+>").replace_all(s, "");
    re(r"\s+").replace_all(&decode(&s), " ").trim().to_owned()
}
fn decode(s: &str) -> String {
    let s = re(r"&#(x?)([0-9a-fA-F]+);").replace_all(s, |c: &regex::Captures| {
        let n = if &c[1] == "x" { u32::from_str_radix(&c[2], 16) } else { c[2].parse() };
        n.ok().and_then(char::from_u32).map(String::from).unwrap_or_default()
    });
    s.replace("&quot;", "\"").replace("&lt;", "<").replace("&gt;", ">").replace("&nbsp;", " ").replace("&amp;", "&")
}

/// For the Search page: each source, whether it's on, and how its last answer went.
pub fn status(platform: &Platform) -> Value {
    let s = platform.store().settings();
    let on = enabled(platform);
    let rows: Vec<Value> = SOURCES.iter().map(|id| {
        let h = health(|h| h.get(id).cloned()).unwrap_or_default();
        let resting = h.rest_until.is_some_and(|u| Instant::now() < u);
        json!({"id": id, "on": on.contains(id), "ok": h.ok, "count": h.count, "ms": h.ms as u64, "at": if h.at > 0 { Some(h.at) } else { None }, "note": h.note, "resting": resting})
    }).collect();
    json!({"available": available(platform), "sources": rows, "searxng_url": s.searxng_url})
}

#[cfg(test)]
mod tests {
    use super::*;
    fn hit(url: &str, content: &str) -> Hit {
        Hit { url: url.into(), title: url.into(), content: content.into(), date: None }
    }
    #[test]
    fn agreement_rises_and_duplicates_merge() {
        let ddg = vec![hit("https://a.example/x", "a"), hit("https://www.b.example/page/", "b short")];
        let wiki = vec![hit("https://b.example/page?utm_source=z", "b, the fuller excerpt")];
        let out = fuse(vec![("duckduckgo", ddg), ("wikipedia", wiki)]);
        assert_eq!(out.len(), 2);
        assert_eq!(out[0]["url"], "https://www.b.example/page/");
        assert_eq!(out[0]["content"], "b, the fuller excerpt");
        assert_eq!(out[0]["via"], json!(["duckduckgo", "wikipedia"]));
        assert_eq!(out[0]["score"], 1.0);
        assert_eq!(same_page("https://arxiv.org/pdf/2610.09198"), same_page("http://arxiv.org/abs/2610.09198v1"));
    }
    #[test]
    fn reads_duckduckgo_html() {
        let html = r#"<div class="result results_links"><a rel="nofollow" class="result__a" href="//duckduckgo.com/l/?uddg=https%3A%2F%2Ftokio.rs%2F&amp;rut=1">Tokio &amp; <b>Rust</b></a>
        <a class="result__snippet" href="//duckduckgo.com/l/?uddg=https%3A%2F%2Ftokio.rs%2F&amp;rut=1">An async <b>runtime</b>&#x27;s home.</a></div>
        <a class="result__a" href="https://duckduckgo.com/y.js?ad_domain=x">Ad</a>
        <a rel="nofollow" class="result__a" href="https://docs.rs/tokio/">tokio - Docs.rs</a>"#;
        let hits = duckduckgo(html);
        assert_eq!(hits.len(), 2);
        assert_eq!((hits[0].url.as_str(), hits[0].title.as_str(), hits[0].content.as_str()), ("https://tokio.rs/", "Tokio & Rust", "An async runtime's home."));
        assert_eq!(hits[1].url, "https://docs.rs/tokio/");
    }
    #[test]
    fn reads_brave_and_duckduckgo_lite() {
        let page = r#"x={title:"tokio::runtime - Rust",url:"/go/v1/abc",is_source_local:false,description:"The \u003Cstrong>Tokio\u003C/strong> runtime.",page_age:"2026-01-02T00:00:00",profile:{name:"Docs.rs"},meta_url:{scheme:"https",netloc:"docs.rs",hostname:"docs.rs",favicon:e,path:"› tokio  › latest  › tokio  › runtime"}},{title:"Long",url:"/go/v1/def",meta_url:{scheme:"https",netloc:"a.example",hostname:"a.example",favicon:e,path:"› a  › … › z"}},{title:"Crate clap - Rust",url:"https://docs.rs/clap/latest/clap/",description:"Parser"}"#;
        let h = brave(page);
        assert_eq!(h.len(), 2);
        assert_eq!((h[0].url.as_str(), h[0].content.as_str(), h[0].date.as_deref()), ("https://docs.rs/tokio/latest/tokio/runtime", "The Tokio runtime.", Some("2026-01-02T00:00:00")));
        assert_eq!(h[1].url, "https://docs.rs/clap/latest/clap/");
        let lite = r#"<a rel="nofollow" href="//duckduckgo.com/l/?uddg=https%3A%2F%2Ftokio.rs%2F&amp;rut=1" class='result-link'>Tokio</a><td class='result-snippet'>An async <b>runtime</b></td>"#;
        let l = duckduckgo_lite(lite);
        assert_eq!((l[0].url.as_str(), l[0].content.as_str()), ("https://tokio.rs/", "An async runtime"));
    }
    #[test]
    fn reads_wikipedia_hn_and_arxiv() {
        let w = parse("wikipedia", r#"{"query":{"search":[{"title":"Tokio (software)","snippet":"<span class=\"searchmatch\">Tokio</span> is a library"}]}}"#).unwrap();
        assert_eq!((w[0].url.as_str(), w[0].content.as_str()), ("https://en.wikipedia.org/wiki/Tokio_(software)", "Tokio is a library"));
        let h = parse("hn", r#"{"hits":[{"title":"Ask HN","url":null,"objectID":"42","points":10,"num_comments":3,"created_at":"2026-01-01T00:00:00Z","story_text":""}]}"#).unwrap();
        assert_eq!(h[0].url, "https://news.ycombinator.com/item?id=42");
        let a = parse("arxiv", "<feed><entry><id>http://arxiv.org/abs/1</id><title>A\n paper</title><summary>Sum</summary><published>2025-01-02T00:00:00Z</published></entry></feed>").unwrap();
        assert_eq!((a[0].url.as_str(), a[0].title.as_str(), a[0].date.as_deref()), ("https://arxiv.org/abs/1", "A paper", Some("2025-01-02T00:00:00Z")));
    }
    /// One real query to every public source. `cargo test -p oscar-core --lib live_oscar -- --ignored --nocapture`
    #[tokio::test]
    #[ignore]
    async fn live_oscar() {
        let q = "rust async runtime research paper";
        let mut lists = vec![];
        for s in ["duckduckgo", "brave", "wikipedia", "marginalia", "hn", "arxiv"] {
            let t = Instant::now();
            let r = fetch(s, q, None, "").await;
            println!("{s}: {} in {} ms", r.as_ref().map(|h| h.len().to_string()).unwrap_or_else(|e| e.to_string()), t.elapsed().as_millis());
            if let Ok(h) = r { lists.push((s, h)); }
        }
        for r in fuse(lists).iter().take(8) {
            println!("{:.2} {} {}", r["score"].as_f64().unwrap(), r["via"], r["url"].as_str().unwrap());
        }
    }
    #[test]
    fn routes_and_guards() {
        let all = ["duckduckgo", "wikipedia", "hn", "arxiv"];
        assert_eq!(route("weather in pune tomorrow", &all), ["duckduckgo", "wikipedia"]);
        assert_eq!(route("best rust web framework", &all), ["duckduckgo", "wikipedia", "hn"]);
        assert!(route("transformer research papers", &all).contains(&"arxiv"));
        assert!(searxng_base("http://localhost:8888").is_ok());
        assert!(searxng_base("http://192.168.1.4:8888").is_err());
        assert!(searxng_base("http://searx.example").is_err());
        assert!(searxng_base("http://user:pw@localhost:8888").is_err());
    }
}
