import { mount } from "svelte";
import "./app.css";
import { apply } from "./lib/motion";

apply();
// The floating Orb's window loads the same page with ?float=orb and shows only the Orb.
if (new URLSearchParams(location.search).get("float") === "orb") {
  void import("./components/FloatOrb.svelte").then((m) => mount(m.default, { target: document.getElementById("app")! }));
} else {
  void Promise.all([import("./App.svelte"), import("./lib/state.svelte")]).then(([App, { app }]) => {
    mount(App.default, { target: document.getElementById("app")! });
    void app.start();
  });
}
