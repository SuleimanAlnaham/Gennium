// Functions of Chrome that WebKit does not have. Many extensions stop at the first one that is missing, before they have
// done anything. This runs ahead of their own scripts, in the worker and on their pages; see `adapt` in src/crx.rs.
//
// Only what is missing is added, and whole groups only when the extension asked for the permission, as in Chrome. What
// cannot be done says so with an error, so that the extension takes its own way out instead of waiting.
(() => {
  const g = globalThis, all = [...new Set([g.chrome, g.browser])].filter(c => c && c.runtime);
  if (g.__gennium || !all.length) return;
  // WebKit makes the groups anew when nobody holds them, and what was added to them would be lost.
  const held = Object.defineProperty(g, "__gennium", { value: [] }).__gennium;
  const add = (o, k, v) => { try { if (o && o[k] === undefined) Object.defineProperty(o, k, { value: v, configurable: true, enumerable: true, writable: true }) } catch {} };
  // Every function takes a callback at the end, or returns a promise.
  const answer = f => (...a) => {
    const back = typeof a.at(-1) === "function" ? a.pop() : null, p = Promise.resolve().then(() => f(...a));
    return back ? void p.then(back, () => back()) : p;
  };
  const is = v => answer(() => v), no = answer(() => { throw new Error("Not supported in this browser") });
  const event = () => {
    const l = new Set;
    return { addListener: f => void l.add(f), removeListener: f => void l.delete(f), hasListener: f => l.has(f), hasListeners: () => l.size > 0, tell: (...a) => l.forEach(f => { try { f(...a) } catch (e) { console.error(e) } }), size: () => l.size };
  };
  const events = (o, names) => names.forEach(n => add(o, n, event()));
  const names = kind => new Proxy({}, { get: (_, k) => typeof k === "string" ? k : undefined, has: () => true, ownKeys: () => [], ...kind });

  // Settings an administrator would make, here Gennium itself; see `admin` in src/crx.rs.
  const admin = JSON.parse('__ADMIN__'), chosen = k => {
    if (k === undefined || k === null) return { ...admin };
    const list = typeof k === "string" ? [k] : Array.isArray(k) ? k : Object.keys(k);
    return { ...(typeof k === "object" && !Array.isArray(k) ? k : {}), ...Object.fromEntries(list.filter(n => n in admin).map(n => [n, admin[n]])) };
  };

  let asked = new Set;
  try { asked = new Set(all[0].runtime.getManifest().permissions) } catch {}

  // ---- the computer is idle or locked: password managers close their vault then ----
  const idle = () => {
    const changed = event(), key = "__gennium_idle", on = changed.addListener;
    let limit = 60, last = "active", timer = 0;
    const ask = secs => all[0].runtime.sendNativeMessage("gennium.idle", { secs }).then(r => typeof r === "string" ? JSON.parse(r) : r);
    const look = async () => {
      const now = await ask(limit).catch(() => null);
      if (!now) return;
      // The worker may have slept while the screen was locked.
      const old = (await all[0].storage?.session?.get(key).catch(() => null))?.[key];
      const missed = old && now.locked > old.at && now.state !== "locked";
      const before = old ? old.state : last;
      all[0].storage?.session?.set({ [key]: { at: now.time, state: now.state } }).catch(() => {});
      last = now.state;
      if (missed) { changed.tell("locked"); if (now.state !== "locked") changed.tell(now.state) }
      else if (before !== now.state) changed.tell(now.state);
    };
    changed.addListener = f => { on(f); if (!timer) { timer = setInterval(look, 15000); look() } };
    return {
      queryState: answer(async secs => (await ask(secs)).state), setDetectionInterval: s => { limit = Math.max(15, s | 0) }, getAutoLockDelay: is(0), onStateChanged: changed,
      IdleState: { ACTIVE: "active", IDLE: "idle", LOCKED: "locked" },
    };
  };
  const rest = asked.has("idle") ? idle() : null;

  for (const c of all) {
    held.push(c, c.runtime, c.tabs, c.windows, c.webNavigation, c.webRequest, c.permissions, c.storage, c.storage?.managed, c.scripting, c.action);
    events(c.runtime, ["onUpdateAvailable", "onSuspend", "onSuspendCanceled", "onRestartRequired", "onBrowserUpdateAvailable", "onConnectExternal", "onMessageExternal"]);
    add(c.runtime, "requestUpdateCheck", is({ status: "no_update" }));
    add(c.runtime, "setUninstallURL", is());
    add(c.runtime, "getContexts", is([]));
    add(c.runtime, "ContextType", names());
    events(c.tabs, ["onZoomChange", "onReplaced", "onHighlighted"]);
    events(c.windows, ["onBoundsChanged"]);
    events(c.webRequest, ["onAuthRequired", "onBeforeRequest", "onBeforeSendHeaders", "onSendHeaders", "onHeadersReceived", "onBeforeRedirect", "onResponseStarted", "onCompleted", "onErrorOccurred"]);
    if (c.webNavigation) {
      events(c.webNavigation, ["onReferenceFragmentUpdated", "onCreatedNavigationTarget", "onTabReplaced"]);
      if (c.webNavigation.onHistoryStateUpdated === undefined) {
        // Pages that change their address without loading.
        const e = event(), busy = new Set;
        add(c.webNavigation, "onHistoryStateUpdated", e);
        c.tabs?.onUpdated?.addListener((tabId, what, tab) => {
          if (what.status === "loading") busy.add(tabId);
          if (what.url && !busy.has(tabId) && what.status === undefined) e.tell({ tabId, url: what.url, frameId: 0, parentFrameId: -1, processId: 0, timeStamp: Date.now(), transitionType: "link", transitionQualifiers: [] });
          if (what.status === "complete") busy.delete(tabId);
        });
      }
    }
    if (c.storage) {
      add(c.storage, "managed", { get: answer(chosen), getBytesInUse: is(0), onChanged: event() });
      add(c.storage.managed, "onChanged", event());
    }
    if (rest) add(c, "idle", rest);
    if (asked.has("notifications")) {
      add(c, "notifications", { create: is(""), update: is(false), clear: is(false), getAll: is({}), getPermissionLevel: is("denied"), onClicked: event(), onClosed: event(), onButtonClicked: event(), onPermissionLevelChanged: event(), onShowSettings: event(), TemplateType: names(), PermissionLevel: names() });
    }
    if (asked.has("offscreen")) {
      add(c, "offscreen", { createDocument: no, closeDocument: no, hasDocument: is(false) });
      held.push(c.offscreen);
      add(c.offscreen, "Reason", names()); // newer versions of WebKit have the rest
    }
    if (asked.has("sidePanel")) add(c, "sidePanel", { open: no, setOptions: is(), getOptions: is({}), setPanelBehavior: is(), getPanelBehavior: is({}) });
    if (asked.has("downloads")) add(c, "downloads", { download: no, search: is([]), cancel: is(), onCreated: event(), onChanged: event(), onErased: event() });
    if (asked.has("management")) {
      const self = () => { const m = c.runtime.getManifest(); return { id: c.runtime.id, name: m.name, version: m.version, enabled: true, installType: "normal", type: "extension", mayDisable: true, permissions: m.permissions || [], hostPermissions: m.host_permissions || [] } };
      add(c, "management", { getSelf: answer(self), getAll: answer(() => [self()]), get: no, setEnabled: no, uninstallSelf: no, onInstalled: event(), onUninstalled: event(), onEnabled: event(), onDisabled: event() });
    }
    if (asked.has("privacy")) {
      // Gennium does not save passwords, so there is nothing to switch off.
      const off = { get: is({ value: false, levelOfControl: "not_controllable" }), set: no, clear: is(), onChange: event() }, group = new Proxy({}, { get: () => off });
      add(c, "privacy", { services: group, network: group, websites: group });
    }
    if (asked.has("declarativeContent")) {
      const rules = { addRules: is([]), removeRules: is(), getRules: is([]) };
      add(c, "declarativeContent", { onPageChanged: { ...event(), ...rules }, PageStateMatcher: class {}, ShowAction: class {}, ShowPageAction: class {}, SetIcon: class {}, RequestContentScript: class {} });
    }
    // Chrome takes addresses with a port here, WebKit does not.
    for (const n of ["contains", "request", "remove"]) {
      const f = c.permissions?.[n];
      if (f) try {
        const plain = q => q?.origins ? { ...q, origins: q.origins.map(o => o.replace(/^([^/]*\/\/[^/:]+):\d+\//, "$1/")) } : q;
        Object.defineProperty(c.permissions, n, { value: (q, ...a) => f.call(c.permissions, plain(q), ...a), configurable: true, enumerable: true, writable: true });
      } catch {}
    }
  }

  // Extensions from Chrome's store look for Chrome by its name.
  const version = "__CHROME__", major = version.split(".")[0], agent = `Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/${version} Safari/537.36`;
  const brands = [{ brand: "Chromium", version: major }, { brand: "Google Chrome", version: major }], me = Object.getPrototypeOf(navigator);
  const about = { brands, mobile: false, platform: "macOS", getHighEntropyValues: async () => ({ brands, mobile: false, platform: "macOS", architecture: "arm", bitness: "64", model: "", platformVersion: "15.0.0", uaFullVersion: version }), toJSON: () => ({ brands, mobile: false, platform: "macOS" }) };
  for (const [k, v] of Object.entries({ userAgent: agent, appVersion: agent.slice(8), vendor: "Google Inc.", userAgentData: about })) {
    try { Object.defineProperty(me, k, { get: () => v, configurable: true }) } catch {}
  }
})();
