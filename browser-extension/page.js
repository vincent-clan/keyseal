// Runs in the page's MAIN world at document_start. Intercepts WebAuthn calls
// so Keyseal can act as a software authenticator. All privileged operations
// happen in the isolated bridge script; this file only converts WebAuthn
// options/results and builds browser-shaped credential objects.

(() => {
  if (globalThis.__keysealPageInstalled) return;
  globalThis.__keysealPageInstalled = true;

  const CHANNEL = "keyseal.webauthn";
  let nextRequestId = 1;
  const pending = new Map();

  function makeDomError(name, message) {
    try {
      return new DOMException(message || name, name || "NotAllowedError");
    } catch {
      const error = new Error(message || name);
      error.name = name || "NotAllowedError";
      return error;
    }
  }

  function bytesToBase64Url(bytes) {
    let binary = "";
    const chunk = 0x8000;
    for (let i = 0; i < bytes.length; i += chunk) {
      binary += String.fromCharCode.apply(null, bytes.subarray(i, i + chunk));
    }
    return btoa(binary).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/g, "");
  }

  function base64UrlToBytes(value) {
    if (!value) return new Uint8Array(0);
    const padded = value.replace(/-/g, "+").replace(/_/g, "/") + "=".repeat((4 - (value.length % 4)) % 4);
    const binary = atob(padded);
    const bytes = new Uint8Array(binary.length);
    for (let i = 0; i < binary.length; i += 1) bytes[i] = binary.charCodeAt(i);
    return bytes;
  }

  function toBufferSourceBytes(input) {
    if (input instanceof ArrayBuffer) return new Uint8Array(input);
    if (ArrayBuffer.isView(input)) {
      return new Uint8Array(input.buffer, input.byteOffset, input.byteLength);
    }
    throw new TypeError("Expected a BufferSource");
  }

  function toBase64Url(input) {
    if (input === undefined || input === null) return "";
    if (typeof input === "string") return input;
    return bytesToBase64Url(toBufferSourceBytes(input));
  }

  function serializePublicKey(kind, publicKey, options) {
    if (!publicKey || typeof publicKey !== "object") throw new TypeError("Invalid publicKey options");
    if (typeof location !== "object" || !location.hostname) throw new TypeError("No page origin");
    const rp = publicKey.rp && typeof publicKey.rp === "object" ? publicKey.rp : {};
    const user = publicKey.user && typeof publicKey.user === "object" ? publicKey.user : {};
    const selection =
      publicKey.authenticatorSelection && typeof publicKey.authenticatorSelection === "object"
        ? publicKey.authenticatorSelection
        : {};
    const rpId = String(
      kind === "create" ? rp.id || location.hostname : publicKey.rpId || location.hostname
    );
    const credentials = (list) =>
      Array.from(list || [])
        .filter((entry) => entry && typeof entry === "object")
        .map((entry) => ({
          type: String(entry.type || "public-key"),
          id_b64: toBase64Url(entry.id),
          transports: Array.from(entry.transports || []).map(String),
        }));

    return {
      rp_id: rpId,
      rp_name: typeof rp.name === "string" ? rp.name : "",
      user_id_b64: user.id !== undefined ? toBase64Url(user.id) : "",
      user_name: typeof user.name === "string" ? user.name : "",
      user_display_name: typeof user.displayName === "string" ? user.displayName : "",
      challenge_b64: toBase64Url(publicKey.challenge),
      pub_key_cred_params: Array.from(publicKey.pubKeyCredParams || []).map((param) => ({
        type: String((param && param.type) || ""),
        alg: Number((param && param.alg) || 0),
      })),
      exclude_credentials: credentials(publicKey.excludeCredentials),
      allow_credentials: credentials(publicKey.allowCredentials),
      user_verification: typeof selection.userVerification === "string" ? selection.userVerification : "preferred",
      resident_key: typeof selection.residentKey === "string" ? selection.residentKey : "",
      mediation: typeof options.mediation === "string" ? options.mediation : "optional",
    };
  }

  function credentialToJSON(credential, kind) {
    const response = credential.response;
    const json = {
      id: credential.id,
      rawId: bytesToBase64Url(new Uint8Array(credential.rawId)),
      type: credential.type,
      authenticatorAttachment: credential.authenticatorAttachment,
      clientExtensionResults: credential.getClientExtensionResults(),
      response: {
        clientDataJSON: bytesToBase64Url(new Uint8Array(response.clientDataJSON)),
      },
    };
    if (kind === "create") {
      json.response.attestationObject = bytesToBase64Url(new Uint8Array(response.attestationObject));
      json.response.transports = response.getTransports();
    } else {
      json.response.authenticatorData = bytesToBase64Url(new Uint8Array(response.authenticatorData));
      json.response.signature = bytesToBase64Url(new Uint8Array(response.signature));
      json.response.userHandle = response.userHandle
        ? bytesToBase64Url(new Uint8Array(response.userHandle))
        : null;
    }
    return json;
  }

  function buildCredential(kind, result) {
    const rawId = base64UrlToBytes(result.credentialIdB64).buffer;
    const clientDataJSON = base64UrlToBytes(result.clientDataJSONB64).buffer;
    let response;
    if (kind === "create") {
      const attestationObject = base64UrlToBytes(result.attestationObjectB64).buffer;
      const authenticatorData = base64UrlToBytes(result.authenticatorDataB64).buffer;
      const spki = result.publicKeySpkiB64
        ? base64UrlToBytes(result.publicKeySpkiB64).buffer
        : null;
      response = {
        clientDataJSON,
        attestationObject,
        getTransports: () => ["internal"],
        getAuthenticatorData: () => authenticatorData,
        getPublicKeyAlgorithm: () => -7,
        getPublicKey: () => spki,
      };
      try {
        if (typeof AuthenticatorAttestationResponse !== "undefined") {
          Object.setPrototypeOf(response, AuthenticatorAttestationResponse.prototype);
        }
      } catch {
        // Fall through with the plain object; all properties are own fields.
      }
    } else {
      const authenticatorData = base64UrlToBytes(result.authenticatorDataB64).buffer;
      const signature = base64UrlToBytes(result.signatureB64).buffer;
      const userHandle = result.userHandleB64 ? base64UrlToBytes(result.userHandleB64).buffer : null;
      response = {
        clientDataJSON,
        authenticatorData,
        signature,
        userHandle,
      };
      try {
        if (typeof AuthenticatorAssertionResponse !== "undefined") {
          Object.setPrototypeOf(response, AuthenticatorAssertionResponse.prototype);
        }
      } catch {
        // See above.
      }
    }

    const credential = {
      id: result.credentialIdB64,
      rawId,
      type: "public-key",
      authenticatorAttachment: "platform",
      response,
      getClientExtensionResults: () => ({}),
      toJSON: () => credentialToJSON(credential, kind),
    };
    try {
      if (typeof PublicKeyCredential !== "undefined") {
        Object.setPrototypeOf(credential, PublicKeyCredential.prototype);
      }
    } catch {
      // Keep the plain object; own properties match PublicKeyCredential.
    }
    return credential;
  }

  function settle(id, action) {
    const entry = pending.get(id);
    if (!entry) return;
    pending.delete(id);
    if (entry.signal && entry.onAbort) {
      entry.signal.removeEventListener("abort", entry.onAbort);
    }
    action(entry);
  }

  window.addEventListener("message", (event) => {
    if (event.source !== window) return;
    const data = event.data;
    if (!data || data.channel !== CHANNEL || data.direction !== "to-page") return;
    if (typeof data.id !== "number") return;
    settle(data.id, (entry) => {
      if (data.fallback) {
        entry.fallback();
        return;
      }
      if (data.error) {
        entry.reject(makeDomError(data.error.name, data.error.message));
        return;
      }
      try {
        entry.resolve(buildCredential(entry.kind, data.result || {}));
      } catch (err) {
        entry.reject(err);
      }
    });
  });

  function intercept(kind, options, original) {
    const publicKey = options.publicKey;
    let serialized;
    try {
      serialized = serializePublicKey(kind, publicKey, options);
    } catch {
      return original.call(navigator.credentials, options);
    }
    const id = nextRequestId++;
    return new Promise((resolve, reject) => {
      const signal = options.signal;
      const entry = {
        kind,
        resolve,
        reject,
        signal,
        onAbort: null,
        fallback: () => {
          let request;
          try {
            request = original.call(navigator.credentials, options);
          } catch (err) {
            reject(err);
            return;
          }
          Promise.resolve(request).then(resolve, reject);
        },
      };
      if (signal) {
        if (signal.aborted) {
          reject(makeDomError("AbortError", "通行密钥请求已取消"));
          return;
        }
        entry.onAbort = () => {
          if (!pending.has(id)) return;
          pending.delete(id);
          window.postMessage({ channel: CHANNEL, direction: "to-bridge", id, type: "abort" }, "*");
          reject(makeDomError("AbortError", "通行密钥请求已取消"));
        };
        signal.addEventListener("abort", entry.onAbort, { once: true });
      }
      pending.set(id, entry);
      window.postMessage(
        {
          channel: CHANNEL,
          direction: "to-bridge",
          id,
          kind,
          options: serialized,
        },
        "*"
      );
    });
  }

  if (typeof navigator === "undefined" || !navigator.credentials) return;
  const proto =
    typeof CredentialsContainer !== "undefined"
      ? CredentialsContainer.prototype
      : Object.getPrototypeOf(navigator.credentials);
  if (!proto || typeof proto.create !== "function" || typeof proto.get !== "function") return;
  const originalCreate = proto.create;
  const originalGet = proto.get;

  proto.create = function create(options) {
    const publicKey = options && options.publicKey;
    if (!publicKey || !publicKey.rp || !publicKey.user || !publicKey.challenge) {
      return originalCreate.call(this, options);
    }
    return intercept("create", options, originalCreate);
  };

  proto.get = function get(options) {
    const publicKey = options && options.publicKey;
    if (!publicKey || !publicKey.challenge) {
      return originalGet.call(this, options);
    }
    // Conditional mediation is a passive browser UI (autofill on load). Keep
    // the browser's own behavior instead of opening a modal on every page.
    if (options.mediation === "conditional") {
      return originalGet.call(this, options);
    }
    return intercept("get", options, originalGet);
  };
})();
