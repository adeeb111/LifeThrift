import { h, icon } from "../ui";
import type { Snapshot } from "../snapshot";
import { app_ } from "../main";

export default function settings(s: Snapshot): HTMLElement {
  const made = new Date(s.made_at).toLocaleString("en-CA", { month: "short", day: "numeric", hour: "2-digit", minute: "2-digit" });
  const row = (ic: string, label: string, sub: string | null, run: () => void, warn = false) =>
    h("button", { class: "list-row", onclick: run }, h("span", { class: warn ? "warn" : "muted" }, icon(ic)),
      h("span", { class: `grow ${warn ? "warn" : ""}` }, label, sub ? h("div", { class: "small muted" }, sub) : null));
  return h("div", {},
    h("div", { class: "group" },
      row("refresh-cw", "Open newer summary", app_.sample() ? "Showing a sample" : `From your PC · ${made}`, app_.refresh)),
    h("div", { class: "group" },
      row("moon", "Light / dark", null, app_.theme),
      app_.sample() ? null : row("lock", "Lock", "Ask for the passphrase next time", app_.lock),
      row("trash-2", "Forget this phone", "Removes the summary and key from here", app_.forget, true)),
    h("p", { class: "hint" }, icon("shield", 14), " Your cloud stores only locked files. Your passphrase opens them on this phone."));
}
