// The approval page's one act: a passkey over this request, then back to the
// client. The host decides everything; this only carries bytes.
"use strict";
(() => {
  const go = document.getElementById("go");
  const said = document.getElementById("said");
  if (!go || !said) return;
  const ask = go.dataset.ask;
  const bytes = (s) => Uint8Array.from(atob(s.replace(/-/g, "+").replace(/_/g, "/")), (c) => c.charCodeAt(0));
  const text = (b) => btoa(String.fromCharCode(...new Uint8Array(b))).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
  const post = async (op, body) => {
    const r = await fetch(`/oauth/approve/${op}`, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) });
    const v = await r.json().catch(() => ({}));
    if (!r.ok) throw new Error(v.error || "this computer did not answer; try again");
    return v;
  };
  if (!window.PublicKeyCredential) {
    go.disabled = true;
    said.textContent = "This browser cannot use a passkey. Open this page in Safari or Chrome.";
    return;
  }
  go.addEventListener("click", async () => {
    go.disabled = true;
    said.textContent = "Waiting for your passkey…";
    try {
      const b = await post("begin", { ask });
      const c = await navigator.credentials.get({
        publicKey: {
          challenge: bytes(b.challenge),
          rpId: b.rp_id,
          allowCredentials: b.allow.map((id) => ({ type: "public-key", id: bytes(id) })),
          userVerification: "required",
          timeout: b.timeout_ms,
        },
      });
      said.textContent = "Checking…";
      const done = await post("finish", {
        ask,
        credential: text(c.rawId),
        client_data_json: text(c.response.clientDataJSON),
        authenticator_data: text(c.response.authenticatorData),
        signature: text(c.response.signature),
      });
      said.textContent = "Approved. Going back to Claude…";
      location.replace(done.to);
    } catch (e) {
      said.textContent = e && e.name === "NotAllowedError" ? "No passkey was used. A security key that cannot store passkeys does not work here: use a passkey kept in this phone, this browser or your password manager. Add one in Worktrees, in Settings → Remote → Web access." : String((e && e.message) || e);
      go.disabled = false;
    }
  });
})();
