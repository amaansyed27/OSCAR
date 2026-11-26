import { mount } from "svelte";
import "./app.css";
import App from "./App.svelte";
import { app } from "./lib/state.svelte";

mount(App, { target: document.getElementById("app")! });
void app.start();
