import "./platform/bootstrapToken";
import { createApp } from "vue";
import App from "./App.vue";
import { router } from "./app/router";
import { installRouteA11y } from "./app/routeA11y";
import "./design/tokens.css";
import "./design/base.css";

// Route titles + focus handoff must be registered before the router starts its
// initial navigation (R6 · C-22).
installRouteA11y(router);
createApp(App).use(router).mount("#app");
