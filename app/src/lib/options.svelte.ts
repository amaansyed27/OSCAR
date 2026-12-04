// Live options for the owner to click and pick before a direction is built out. The bar to
// switch them shows only while picks are open. After the owner picks, the losing variants are
// removed and this file goes.
type Picks = { orb: "ring" | "card" | "hold"; companion: "pad" | "ring" };
const DEFAULTS: Picks = { orb: "ring", companion: "pad" };

function read(): Picks {
  try {
    return { ...DEFAULTS, ...JSON.parse(localStorage.getItem("oscar.options") ?? "{}") };
  } catch {
    return { ...DEFAULTS };
  }
}
export const options = $state<Picks>(read());
export function pick<K extends keyof Picks>(key: K, value: Picks[K]) {
  options[key] = value;
  try {
    localStorage.setItem("oscar.options", JSON.stringify(options));
  } catch {
    /* a convenience */
  }
}
