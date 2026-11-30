// A local stand-in for an OAuth-protected MCP server and for Google, for tests. No dependencies.
// Prints "PORT <n>" once listening. Every token it issues starts with "tok_", so a test can
// check none was stored or logged in the clear.
//  - MCP auth per the spec: protected-resource metadata, authorization-server metadata,
//    dynamic client registration, /authorize (redirects straight back), /token with PKCE S256.
//  - Google-shaped: /o/oauth2/v2/auth, /token, /revoke, /v1/userinfo, Gmail, Calendar, Drive.
//  - POST /expire-all ends every sign-in (refresh then answers invalid_grant); GET /stats.
import { createServer } from "node:http";
import { createHash, randomBytes } from "node:crypto";

let base = "";
const codes = new Map();      // code -> { challenge, redirect, client }
const access = new Map();     // token -> expires (ms)
const refresh = new Set();
const stats = { registered: 0, authorized: 0, refreshed: 0, revoked: 0, pkceFailed: 0, mcpCalls: 0 };
const token = () => "tok_" + randomBytes(12).toString("hex");
const b64url = (buf) => buf.toString("base64").replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");

const json = (res, status, body, headers = {}) => {
  res.writeHead(status, { "Content-Type": "application/json", ...headers });
  res.end(JSON.stringify(body));
};
const body = (req) => new Promise((ok) => { let d = ""; req.on("data", (c) => (d += c)); req.on("end", () => ok(d)); });
const bearer = (req) => {
  const t = (req.headers.authorization || "").replace(/^Bearer /, "");
  return access.has(t) && access.get(t) > Date.now();
};

function issue(res, withRefresh = true) {
  const a = token();
  access.set(a, Date.now() + 3600_000);
  const out = { access_token: a, token_type: "Bearer", expires_in: 3600,
    scope: "openid email https://www.googleapis.com/auth/drive.file https://www.googleapis.com/auth/gmail.readonly https://www.googleapis.com/auth/calendar.readonly" };
  if (withRefresh) { const r = token(); refresh.add(r); out.refresh_token = r; }
  json(res, 200, out);
}

const tools = [{ name: "whoami", description: "Says who is signed in.", annotations: { readOnlyHint: true },
  inputSchema: { type: "object", properties: {} } }];

async function mcp(req, res) {
  if (req.method !== "POST") { res.writeHead(405); return res.end(); }
  if (!bearer(req)) {
    res.writeHead(401, { "WWW-Authenticate": `Bearer resource_metadata="${base}/.well-known/oauth-protected-resource/mcp"` });
    return res.end();
  }
  const msg = JSON.parse(await body(req));
  if (msg.id === undefined) { res.writeHead(202); return res.end(); }
  stats.mcpCalls++;
  const reply = (result) => json(res, 200, { jsonrpc: "2.0", id: msg.id, result });
  switch (msg.method) {
    case "initialize": return reply({ protocolVersion: msg.params?.protocolVersion ?? "2025-06-18",
      capabilities: { tools: {} }, serverInfo: { name: "fake-oauth-mcp", version: "0.1.0" } });
    case "tools/list": return reply({ tools });
    case "tools/call": return reply({ content: [{ type: "text", text: "hello owner" }], isError: false });
    default: return json(res, 200, { jsonrpc: "2.0", id: msg.id, error: { code: -32601, message: "no" } });
  }
}

function authorize(url, res) {
  const q = url.searchParams;
  if (q.get("code_challenge_method") !== "S256" || !q.get("code_challenge")) {
    res.writeHead(400); return res.end("PKCE required");
  }
  const code = "code_" + randomBytes(8).toString("hex");
  codes.set(code, { challenge: q.get("code_challenge"), redirect: q.get("redirect_uri"), client: q.get("client_id") });
  stats.authorized++;
  const back = new URL(q.get("redirect_uri"));
  back.searchParams.set("code", code);
  back.searchParams.set("state", q.get("state") ?? "");
  back.searchParams.set("iss", base);
  res.writeHead(302, { Location: back.toString() });
  res.end();
}

async function tokenEndpoint(req, res) {
  const form = new URLSearchParams(await body(req));
  if (form.get("grant_type") === "authorization_code") {
    const c = codes.get(form.get("code"));
    codes.delete(form.get("code"));
    if (!c) return json(res, 400, { error: "invalid_grant" });
    const expected = b64url(createHash("sha256").update(form.get("code_verifier") ?? "").digest());
    if (expected !== c.challenge || form.get("redirect_uri") !== c.redirect) {
      stats.pkceFailed++;
      return json(res, 400, { error: "invalid_grant" });
    }
    return issue(res);
  }
  if (form.get("grant_type") === "refresh_token") {
    if (!refresh.has(form.get("refresh_token"))) return json(res, 400, { error: "invalid_grant", error_description: "Token has been expired or revoked." });
    stats.refreshed++;
    return issue(res, false);
  }
  json(res, 400, { error: "unsupported_grant_type" });
}

const b64 = (s) => b64url(Buffer.from(s));
const message = { id: "m1", snippet: "Invoice due Friday", payload: { mimeType: "multipart/alternative",
  headers: [{ name: "From", value: "Ana <ana@example.test>" }, { name: "Subject", value: "Invoice 42" },
    { name: "Date", value: "Mon, 30 Nov 2026 09:00:00 +0530" }, { name: "To", value: "owner@example.test" }],
  parts: [{ mimeType: "text/plain", body: { data: b64("Please pay invoice 42 by Friday.") } }] } };

const server = createServer(async (req, res) => {
  const url = new URL(req.url, base);
  const p = url.pathname;
  if (p === "/.well-known/oauth-protected-resource/mcp" || p === "/.well-known/oauth-protected-resource")
    return json(res, 200, { resource: `${base}/mcp`, authorization_servers: [base], scopes_supported: ["mcp"] });
  if (p === "/.well-known/oauth-authorization-server" || p === "/.well-known/openid-configuration")
    return json(res, 200, { issuer: base, authorization_endpoint: `${base}/authorize`, token_endpoint: `${base}/token`,
      registration_endpoint: `${base}/register`, response_types_supported: ["code"],
      grant_types_supported: ["authorization_code", "refresh_token"], code_challenge_methods_supported: ["S256"],
      token_endpoint_auth_methods_supported: ["none"], authorization_response_iss_parameter_supported: true });
  if (p === "/register" && req.method === "POST") {
    const asked = JSON.parse(await body(req));
    stats.registered++;
    return json(res, 201, { ...asked, client_id: "client_" + stats.registered, token_endpoint_auth_method: "none" });
  }
  if (p === "/authorize" || p === "/o/oauth2/v2/auth") return authorize(url, res);
  if (p === "/token" && req.method === "POST") return tokenEndpoint(req, res);
  if (p === "/revoke" && req.method === "POST") {
    const t = new URLSearchParams(await body(req)).get("token");
    refresh.delete(t); access.delete(t); stats.revoked++;
    return json(res, 200, {});
  }
  if (p === "/expire-all" && req.method === "POST") { refresh.clear(); access.clear(); return json(res, 200, {}); }
  if (p === "/stats") return json(res, 200, stats);
  if (p === "/mcp") return mcp(req, res);
  if (!bearer(req)) return json(res, 401, { error: { code: 401, message: "Invalid Credentials", status: "UNAUTHENTICATED" } });
  if (p === "/v1/userinfo") return json(res, 200, { email: "owner@example.test", email_verified: true });
  if (p === "/gmail/v1/users/me/messages") return json(res, 200, { messages: [{ id: "m1", threadId: "t1" }] });
  if (p === "/gmail/v1/users/me/messages/m1") return json(res, 200, message);
  if (p === "/calendar/v3/calendars/primary/events")
    return json(res, 200, { items: [{ summary: "Standup", start: { dateTime: "2026-12-01T09:30:00+05:30" },
      end: { dateTime: "2026-12-01T09:45:00+05:30" }, htmlLink: "https://calendar.example.test/e1" }] });
  if (p === "/drive/v3/files") return json(res, 200, { files: [{ id: "f1", name: "notes.md", mimeType: "text/markdown" }] });
  if (p === "/upload/drive/v3/files" && req.method === "POST") {
    const raw = await body(req);
    const name = /"name":"([^"]+)"/.exec(raw)?.[1] ?? "file";
    return json(res, 200, { id: "f2", name, webViewLink: "https://drive.example.test/f2" });
  }
  json(res, 404, { error: "not found" });
});

server.listen(0, "127.0.0.1", () => {
  base = `http://127.0.0.1:${server.address().port}`;
  console.log(`PORT ${server.address().port}`);
});
