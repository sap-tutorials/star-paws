const ASSET_VER = "20261222v42";
import init, { StarPawsEngine } from "/pkg/star_paws.js?v=20261222v42";

const MODEL_SLUGS = [
  "kasimir_pilot",
  "sleigh_hull",
  "krampus_raider",
  "krampus_grappler",
  "krampus_boss",
  "gift_box",
  "candy_cane",
  "asteroid",
  "coal_mine",
  "comet_core",
];

const WEAPON_LABELS = ["", "LV.1 PEPPERMINT", "LV.2 TWIN HOLLY", "LV.3 STARBURST"];

const $ = (id) => document.getElementById(id);

async function boot() {
  await init(`/pkg/star_paws_bg.wasm?v=${ASSET_VER}`);

  const canvas = $("game-canvas");
  const syncCanvasSize = (eng) => {
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    const w = Math.max(64, Math.floor(window.innerWidth * dpr));
    const h = Math.max(64, Math.floor(window.innerHeight * dpr));
    if (canvas.width !== w || canvas.height !== h) {
      canvas.width = w;
      canvas.height = h;
      if (eng) eng.resize(w, h);
    }
  };
  syncCanvasSize(null);

  const engine = new StarPawsEngine("game-canvas");
  window.addEventListener("resize", () => syncCanvasSize(engine));

  // Load both 1024x1024 PBR-lite WebP texture atlases + all 10 high-poly .spmesh models in parallel!
  const statusEl = $("loading-status");
  const loadTexImg = (url) =>
    new Promise((resolve, reject) => {
      const im = new Image();
      im.onload = () => resolve(im);
      im.onerror = () => reject(new Error(`Failed loading texture ${url}`));
      im.src = url;
    });

  await Promise.all([
    loadTexImg(`/assets/textures/hero_holiday_atlas.webp?v=${ASSET_VER}`).then((im) =>
      engine.upload_atlas_image(0, im)
    ),
    loadTexImg(`/assets/textures/cosmic_krampus_atlas.webp?v=${ASSET_VER}`).then((im) =>
      engine.upload_atlas_image(1, im)
    ),
    ...MODEL_SLUGS.map(async (slug) => {
      const resp = await fetch(`/assets/models/${slug}.spmesh?v=${ASSET_VER}`);
      if (!resp.ok) throw new Error(`Failed loading ${slug}.spmesh (${resp.status})`);
      const buf = new Uint8Array(await resp.arrayBuffer());
      engine.upload_model(slug, buf);
    }),
  ]);
  statusEl.textContent = "v4.2 • Cartoon Squadron Livery";

  // State for Co-Pilot Roster UI
  let selectedIndex = 0;
  let catalog = [];
  let lastSnap = null;
  let lastPhase = "";

  function renderCatalog(jsonStr) {
    catalog = JSON.parse(jsonStr);
    const grid = $("copilot-grid");
    grid.innerHTML = "";
    catalog.forEach((c) => {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "hero-tile" + (c.index === selectedIndex ? " selected" : "");
      const parts = c.name.split(" ");
      const shortName =
        parts[0] === "Thomas" && parts[1] ? `T. ${parts[1]}` : parts[0];
      btn.innerHTML = `
        ${c.cleared ? '<span class="hero-star" title="Cleared Holiday Run!">★</span>' : ""}
        <img src="${c.portrait_url}" alt="${c.name}" loading="lazy">
        <span>${shortName}</span>
      `;
      btn.addEventListener("click", () => {
        engine.unlock_audio();
        selectedIndex = c.index;
        renderCatalog(engine.select_copilot(c.index));
      });
      grid.appendChild(btn);
    });

    const cur = catalog[selectedIndex] || catalog[0];
    if (cur) {
      $("spotlight-card").style.setProperty("--spot-accent", cur.accent_hex);
      $("spot-portrait").src = cur.portrait_url;
      $("spot-callsign").textContent = cur.callsign + (cur.cleared ? " ★" : "");
      $("spot-name").textContent = cur.name;
      $("spot-buff-title").textContent = cur.buff_title;
      $("spot-buff-desc").textContent = cur.buff_desc;

      const retroBtn = $("btn-retro-skin");
      if (cur.supports_retro_skins) {
        retroBtn.classList.remove("hidden");
        retroBtn.textContent = `🕹️ Mode: ${cur.retro_label} (Click to Cycle!)`;
      } else {
        retroBtn.classList.add("hidden");
      }
    }
  }

  renderCatalog(engine.copilots_catalog_json());

  function renderLeaderboardInto(elId) {
    const entries = JSON.parse(engine.leaderboard_json());
    const box = $(elId);
    if (!entries.length) {
      box.innerHTML = "<div style='color:var(--text-dim); text-align:center;'>No flights logged yet — launch Kasimir's Sleigh-Fighter to set the first score!</div>";
      return;
    }
    box.innerHTML =
      "<div style='font-weight:800; color:var(--gold); margin-bottom:6px;'>🏆 Local Hall of Fame</div>" +
      entries
        .map(
          (e, idx) =>
            `<div class="lb-row"><span>#${idx + 1} <strong>${e.score.toLocaleString()}</strong> (${e.rank}) • 🎁 ${e.gifts_saved}</span><span>w/ ${e.copilot_name}</span></div>`
        )
        .join("");
  }

  // Input Handling (Desktop Mouse + Keyboard + Gamepad + Mobile Virtual Touch)
  const keys = new Set();
  let aimX = 0;
  let aimY = 0;
  let usingPointerAim = false;
  let mouseFire = false;
  let mouseCharge = false;
  let rollQueued = false;
  let lastTapKey = "";
  let lastTapTime = 0;

  let touchMode = "auto"; // auto | on | off
  let hasSeenTouch = navigator.maxTouchPoints > 0;
  let touchAutoFire = true;
  let touchCharge = false;
  let touchBoost = false;
  let stickTouchId = null;
  let stickX = 0;
  let stickY = 0;

  function syncTouchVisibility(inFlight) {
    const active = touchMode === "on" || (touchMode === "auto" && hasSeenTouch);
    $("touch-controls").classList.toggle("hidden", !(active && inFlight));
  }

  window.addEventListener("pointermove", (e) => {
    if (e.pointerType === "touch") return;
    usingPointerAim = true;
    aimX = (e.clientX / Math.max(window.innerWidth, 1)) * 2 - 1;
    aimY = -((e.clientY / Math.max(window.innerHeight, 1)) * 2 - 1);
  });

  canvas.addEventListener("mousedown", (e) => {
    engine.unlock_audio();
    if (e.button === 0) mouseFire = true;
    if (e.button === 1) {
      e.preventDefault();
      rollQueued = true;
    }
    if (e.button === 2) mouseCharge = true;
  });
  window.addEventListener("mouseup", (e) => {
    if (e.button === 0) mouseFire = false;
    if (e.button === 2) mouseCharge = false;
  });
  canvas.addEventListener("contextmenu", (e) => e.preventDefault());

  window.addEventListener("keydown", (e) => {
    const code = e.code;
    if (!e.repeat && (code === "KeyA" || code === "KeyD" || code === "ArrowLeft" || code === "ArrowRight")) {
      const now = performance.now();
      if (lastTapKey === code && now - lastTapTime < 260) {
        rollQueued = true;
      }
      lastTapKey = code;
      lastTapTime = now;
    }
    if (code === "KeyE") rollQueued = true;
    if (code === "Space") e.preventDefault();
    keys.add(code);
  });
  window.addEventListener("keyup", (e) => keys.delete(e.code));

  // Virtual Thumbstick
  const stickZone = $("touch-stick-zone");
  const stickNub = $("touch-stick-nub");
  function updateStickFromTouch(touch) {
    const rect = stickZone.getBoundingClientRect();
    const cx = rect.left + rect.width * 0.5;
    const cy = rect.top + rect.height * 0.5;
    const maxR = rect.width * 0.42;
    let dx = touch.clientX - cx;
    let dy = touch.clientY - cy;
    const dist = Math.hypot(dx, dy);
    if (dist > maxR) {
      dx = (dx / dist) * maxR;
      dy = (dy / dist) * maxR;
    }
    stickNub.style.transform = `translate(${dx.toFixed(1)}px, ${dy.toFixed(1)}px)`;
    stickX = dx / maxR;
    stickY = -dy / maxR;
    aimX = stickX;
    aimY = stickY;
  }

  stickZone.addEventListener("touchstart", (e) => {
    e.preventDefault();
    hasSeenTouch = true;
    engine.unlock_audio();
    const t = e.changedTouches[0];
    stickTouchId = t.identifier;
    updateStickFromTouch(t);
  }, { passive: false });

  stickZone.addEventListener("touchmove", (e) => {
    e.preventDefault();
    for (const t of e.changedTouches) {
      if (t.identifier === stickTouchId) updateStickFromTouch(t);
    }
  }, { passive: false });

  const resetStick = (e) => {
    for (const t of e.changedTouches) {
      if (t.identifier === stickTouchId) {
        stickTouchId = null;
        stickX = 0;
        stickY = 0;
        stickNub.style.transform = "translate(0px, 0px)";
      }
    }
  };
  stickZone.addEventListener("touchend", resetStick);
  stickZone.addEventListener("touchcancel", resetStick);

  // Touch Action Buttons
  $("tbtn-fire").addEventListener("click", () => {
    touchAutoFire = !touchAutoFire;
    $("tbtn-fire").classList.toggle("active", touchAutoFire);
  });
  const bindHoldBtn = (id, setter) => {
    const el = $(id);
    const on = (e) => { e.preventDefault(); engine.unlock_audio(); setter(true); el.classList.add("active"); };
    const off = (e) => { e.preventDefault(); setter(false); el.classList.remove("active"); };
    el.addEventListener("touchstart", on, { passive: false });
    el.addEventListener("touchend", off, { passive: false });
    el.addEventListener("touchcancel", off, { passive: false });
    el.addEventListener("mousedown", on);
    el.addEventListener("mouseup", off);
  };
  bindHoldBtn("tbtn-torpedo", (v) => { touchCharge = v; });
  bindHoldBtn("tbtn-boost", (v) => { touchBoost = v; });
  $("tbtn-roll").addEventListener("touchstart", (e) => {
    e.preventDefault();
    rollQueued = true;
  }, { passive: false });
  $("tbtn-roll").addEventListener("click", () => { rollQueued = true; });

  // UI Buttons
  $("btn-launch").addEventListener("click", () => {
    $("debrief-modal").classList.add("hidden");
    engine.start_run();
  });
  $("btn-retry").addEventListener("click", () => {
    $("debrief-modal").classList.add("hidden");
    engine.start_run();
  });
  $("btn-back-hangar").addEventListener("click", () => {
    $("debrief-modal").classList.add("hidden");
    renderCatalog(engine.copilots_catalog_json());
    engine.return_to_hangar();
  });
  $("btn-hud-hangar").addEventListener("click", () => {
    renderCatalog(engine.copilots_catalog_json());
    engine.return_to_hangar();
  });
  $("btn-retro-skin").addEventListener("click", () => {
    renderCatalog(engine.cycle_retro_skin());
  });
  $("btn-manual").addEventListener("click", () => {
    renderLeaderboardInto("manual-leaderboard");
    $("manual-modal").classList.remove("hidden");
  });
  $("btn-close-manual").addEventListener("click", () => {
    $("manual-modal").classList.add("hidden");
  });
  $("btn-touch-toggle").addEventListener("click", () => {
    touchMode = touchMode === "auto" ? "on" : touchMode === "on" ? "off" : "auto";
    $("btn-touch-toggle").textContent = `Touch Pad: ${touchMode.toUpperCase()}`;
  });

  const handleMute = () => {
    const muted = engine.toggle_mute();
    $("btn-mute").textContent = muted ? "🔇 Muted" : "🔊 Audio";
    $("btn-hud-mute").textContent = muted ? "🔇" : "🔊";
  };
  $("btn-mute").addEventListener("click", handleMute);
  $("btn-hud-mute").addEventListener("click", handleMute);

  $("btn-fullscreen").addEventListener("click", () => {
    if (!document.fullscreenElement) {
      document.documentElement.requestFullscreen?.();
    } else {
      document.exitFullscreen?.();
    }
  });

  // Downloadable Holiday Pilot Score Card PNG (100% Client-Side Serverless!)
  $("btn-share-card").addEventListener("click", async () => {
    if (!lastSnap) return;
    const c = document.createElement("canvas");
    c.width = 1080;
    c.height = 560;
    const ctx = c.getContext("2d");

    const grad = ctx.createLinearGradient(0, 0, 1080, 560);
    grad.addColorStop(0, "#08142e");
    grad.addColorStop(0.55, "#162d5e");
    grad.addColorStop(1, "#3b102b");
    ctx.fillStyle = grad;
    ctx.fillRect(0, 0, 1080, 560);

    // Star dust
    for (let i = 0; i < 120; i++) {
      ctx.fillStyle = i % 3 === 0 ? "#ffd863" : "#ffffff";
      ctx.globalAlpha = 0.25 + (i % 5) * 0.14;
      ctx.beginPath();
      ctx.arc((i * 173) % 1080, (i * 97) % 560, 1 + (i % 3), 0, Math.PI * 2);
      ctx.fill();
    }
    ctx.globalAlpha = 1;

    ctx.strokeStyle = "#ffd863";
    ctx.lineWidth = 4;
    ctx.strokeRect(22, 22, 1036, 516);

    const loadImg = (src) =>
      new Promise((resolve) => {
        const im = new Image();
        im.onload = () => resolve(im);
        im.onerror = () => resolve(null);
        im.src = src;
      });

    const [kasImg, copImg] = await Promise.all([
      loadImg("/assets/ui/kasimir_emblem.webp"),
      loadImg(lastSnap.copilot_portrait),
    ]);

    if (kasImg) ctx.drawImage(kasImg, 62, 110, 190, 190);
    if (copImg) ctx.drawImage(copImg, 828, 110, 190, 190);

    ctx.fillStyle = "#ffd863";
    ctx.font = "900 38px system-ui, sans-serif";
    ctx.textAlign = "center";
    ctx.fillText("STAR PAWS: KASIMIR'S HOLIDAY RUN", 540, 82);

    ctx.fillStyle = "#a8c7e8";
    ctx.font = "700 22px system-ui, sans-serif";
    ctx.fillText(
      lastSnap.phase === "victory"
        ? "★ MECHA-KRAMPUS DEFEATED • HOLIDAY CONVOY SAVED ★"
        : "HOLIDAY FLIGHT LOG • SAP DEVELOPER COMMUNITY",
      540,
      122
    );

    ctx.fillStyle = "#ffffff";
    ctx.font = "900 72px system-ui, sans-serif";
    ctx.fillText(lastSnap.score.toLocaleString(), 540, 225);

    ctx.fillStyle = "#3ee6ff";
    ctx.font = "800 26px system-ui, sans-serif";
    ctx.fillText(
      `RANK ${lastSnap.rank}   •   🎁 ${lastSnap.gifts_saved} GIFTS SAVED`,
      540,
      275
    );

    ctx.fillStyle = "#ffd863";
    ctx.font = "800 26px system-ui, sans-serif";
    ctx.fillText(
      `Pilot: Kasimir the Cat   +   Co-Pilot: ${lastSnap.copilot_name} (${lastSnap.copilot_callsign})`,
      540,
      365
    );

    ctx.fillStyle = "#a8c7e8";
    ctx.font = "600 18px system-ui, sans-serif";
    ctx.fillText("Built with Pure Rust + WebAssembly + WebGL2 + sap-btp-rs on SAP BTP", 540, 495);

    const link = document.createElement("a");
    link.download = `star-paws-${lastSnap.copilot_id}-${lastSnap.score}.png`;
    link.href = c.toDataURL("image/png");
    link.click();
  });

  // Main 60–120+ FPS Loop
  let prevTime = performance.now();

  function tick(now) {
    const dt = Math.min(0.05, Math.max(0.001, (now - prevTime) * 0.001));
    prevTime = now;

    // Keyboard & optional Gamepad polling
    let moveX = (keys.has("KeyD") || keys.has("ArrowRight") ? 1 : 0) - (keys.has("KeyA") || keys.has("ArrowLeft") ? 1 : 0);
    let moveY = (keys.has("KeyW") || keys.has("ArrowUp") ? 1 : 0) - (keys.has("KeyS") || keys.has("ArrowDown") ? 1 : 0);
    let gpFire = false;
    let gpCharge = false;
    let gpBoost = false;

    const pads = navigator.getGamepads ? navigator.getGamepads() : [];
    const pad = pads && pads[0];
    if (pad) {
      if (Math.abs(pad.axes[0] || 0) > 0.15) aimX = pad.axes[0];
      if (Math.abs(pad.axes[1] || 0) > 0.15) aimY = -pad.axes[1];
      gpFire = Boolean(pad.buttons[0]?.pressed || pad.buttons[7]?.pressed);
      gpCharge = Boolean(pad.buttons[1]?.pressed || pad.buttons[6]?.pressed);
      gpBoost = Boolean(pad.buttons[2]?.pressed);
      if (pad.buttons[4]?.pressed || pad.buttons[5]?.pressed) rollQueued = true;
    }

    // Only nudge aimX/aimY from WASD/Arrows if the player is NOT aiming with a Mouse!
    // When using a Mouse, WASD dodges the Sleigh-Fighter independently while the Mouse aims freely anywhere on screen!
    if (!usingPointerAim && (moveX !== 0 || moveY !== 0)) {
      aimX = Math.max(-1, Math.min(1, aimX + moveX * dt * 1.65));
      aimY = Math.max(-1, Math.min(1, aimY + moveY * dt * 1.65));
    }

    const touchControlsVisible = !$("touch-controls").classList.contains("hidden");
    const fire = mouseFire || keys.has("Space") || gpFire || (touchControlsVisible && touchAutoFire);
    const charge = mouseCharge || keys.has("ShiftLeft") || keys.has("ShiftRight") || gpCharge || touchCharge;
    const boost = keys.has("KeyF") || gpBoost || touchBoost;
    const brake = keys.has("KeyQ");
    const doRoll = rollQueued;
    rollQueued = false;

    const snap = JSON.parse(
      engine.frame(dt, aimX, aimY, moveX + stickX * 0.35, moveY + stickY * 0.35, fire, charge, boost, brake, doRoll)
    );
    lastSnap = snap;

    const inFlight = snap.phase === "playing" || snap.phase === "sector_clear";
    document.body.classList.toggle("in-flight", snap.phase === "playing");
    $("hangar-screen").classList.toggle("hidden", snap.phase !== "hangar");
    $("top-bar").classList.toggle("hidden", !inFlight);
    $("aim-reticle").classList.toggle("hidden", snap.phase !== "playing");
    syncTouchVisibility(inFlight);

    const tBracket = $("target-bracket");
    if (inFlight) {
      $("shield-fill").style.width = `${snap.shield_pct}%`;
      $("boost-fill").style.width = `${snap.boost_pct}%`;
      $("weapon-pill").textContent = WEAPON_LABELS[snap.weapon_tier] || "LV.1";
      $("torpedo-pill").textContent =
        snap.lock_count > 0
          ? `LOCKED ×${snap.lock_count}!`
          : `TORPEDO ${snap.charge_pct}%`;
      $("aegis-pill").classList.toggle("hidden", !snap.aegis_ready);
      $("score-val").textContent = snap.score.toLocaleString();
      $("gifts-val").textContent =
        snap.combo_count > 1 ? `${snap.gifts_saved} (×${snap.combo_count})` : String(snap.gifts_saved);

      // Reticle screen coordinates
      const rx = (aimX * 0.5 + 0.5) * window.innerWidth;
      const ry = (-aimY * 0.5 + 0.5) * window.innerHeight;
      const ret = $("aim-reticle");
      ret.style.left = `${rx.toFixed(1)}px`;
      ret.style.top = `${ry.toFixed(1)}px`;
      ret.classList.toggle("locked", snap.charge_pct >= 60);
      ret.classList.toggle("on-target", Boolean(snap.target_assist_ndc));

      if (snap.target_assist_ndc && snap.phase === "playing") {
        const tx = (snap.target_assist_ndc[0] * 0.5 + 0.5) * window.innerWidth;
        const ty = (-snap.target_assist_ndc[1] * 0.5 + 0.5) * window.innerHeight;
        tBracket.style.left = `${tx.toFixed(1)}px`;
        tBracket.style.top = `${ty.toFixed(1)}px`;
        tBracket.classList.remove("hidden");
      } else {
        tBracket.classList.add("hidden");
      }
    } else {
      tBracket.classList.add("hidden");
    }

    // Boss HUD
    $("boss-hud").classList.toggle("hidden", !(inFlight && snap.boss_active));
    if (snap.boss_active) {
      $("boss-fill").style.width = `${snap.boss_hp_pct}%`;
      $("boss-label").textContent =
        snap.boss_shields_remaining > 0
          ? `MECHA-KRAMPUS DREADNOUGHT • ${snap.boss_shields_remaining} SHIELD CRYSTALS ACTIVE`
          : "MECHA-KRAMPUS DREADNOUGHT • FURNACE CORE EXPOSED!";
    }

    // Sector Banner
    $("sector-banner").classList.toggle("hidden", !(inFlight && snap.show_sector_banner));
    if (snap.show_sector_banner) {
      $("sector-title").textContent = snap.sector_title;
      $("sector-subtitle").textContent = snap.sector_subtitle;
    }

    // Bottom Co-Pilot Holographic Comms Window
    const commsBox = $("comms-box");
    if (snap.comms && inFlight) {
      commsBox.classList.remove("hidden");
      commsBox.style.setProperty("--comms-accent", snap.comms.accent_hex);
      if ($("comms-portrait").getAttribute("src") !== snap.comms.portrait_url) {
        $("comms-portrait").src = snap.comms.portrait_url;
      }
      $("comms-header").textContent = `${snap.comms.speaker_name} // ${snap.comms.callsign}`;
      $("comms-text").textContent = snap.comms.text;
    } else {
      commsBox.classList.add("hidden");
    }

    // Debrief transition
    if ((snap.phase === "victory" || snap.phase === "game_over") && lastPhase !== snap.phase) {
      const won = snap.phase === "victory";
      $("debrief-title").textContent = won
        ? "🎄 MECHA-KRAMPUS DEFEATED!"
        : "💥 SLEIGH-FIGHTER SHIELDS DEPLETED";
      $("debrief-sub").textContent = won
        ? `Kasimir & ${snap.copilot_name} delivered holiday cheer across all 3 sectors!`
        : `${snap.copilot_name}: "Quick hull patch in the hangar and we'll get 'em next run, Kasimir!"`;
      $("debrief-rank").textContent = snap.rank;
      $("debrief-copilot-img").src = snap.copilot_portrait;
      $("debrief-stats").textContent = `Score: ${snap.score.toLocaleString()}   •   🎁 Gifts Saved: ${snap.gifts_saved}`;
      renderLeaderboardInto("debrief-leaderboard");
      renderCatalog(engine.copilots_catalog_json());
      $("debrief-modal").classList.remove("hidden");
    }
    lastPhase = snap.phase;

    requestAnimationFrame(tick);
  }

  requestAnimationFrame(tick);
}

boot().catch((err) => {
  console.error("Star Paws boot error:", err);
  const st = $("loading-status");
  if (st) st.textContent = `Error: ${err.message || err}`;
});
