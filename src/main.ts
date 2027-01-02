import { mount } from "svelte";
import App from "./App.svelte";
import "./app.css";
import { followViewport } from "./lib/viewport";

followViewport(window);

mount(App, { target: document.getElementById("app")! });
