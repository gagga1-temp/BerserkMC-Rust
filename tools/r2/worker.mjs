const releases = "https://github.com/gagga1-temp/BerserkMC-Rust/releases";
const latest = "latest/update.json";
const version = /^v(0|[1-9]\d{0,7})\.(0|[1-9]\d{0,7})\.(0|[1-9]\d{0,7})$/;

function packages(tag) {
  return [
    "BerserkMC-Windows-x64.zip",
    "BerserkMC-Linux-amd64.deb",
    "BerserkMC-Linux-x86_64.tar.gz",
    "BerserkMC-macOS-Universal.tar.gz",
    "berserkmc-" + tag.slice(1) + "-1-x86_64.pkg.tar.zst"
  ];
}

// Only the repository's published latest release can supply names, bytes and checksums.
async function mirror(bucket, tag) {
  const previous = await bucket.head(latest);
  const current = previous?.customMetadata?.tag;
  if (current === tag) return true;
  if (current && current.localeCompare(tag, "en", {numeric:true}) > 0) return false;
  const response = await fetch(releases + "/latest/download/update.json", {
    redirect: "follow", cf: { cacheEverything: true, cacheTtl: 30 }
  });
  if (!response.ok) throw new Error("Manifest unavailable");
  const raw = await response.text();
  const release = JSON.parse(raw);
  if (release.tag_name !== tag) return false;
  const names = packages(tag);
  const assets = release.assets;
  if (!Array.isArray(assets) || assets.length !== names.length ||
      !names.every(name => assets.some(a => a.name === name &&
        Number.isSafeInteger(a.size) && a.size > 0 && a.size < 512 * 1024 * 1024 &&
        /^sha256:[a-f0-9]{64}$/.test(a.digest)))) throw new Error("Invalid manifest");

  for (const {name, size, digest} of assets) {
    const key = tag + "/" + name;
    const sha256 = digest.slice(7);
    const stored = await bucket.head(key);
    if (stored) {
      if (stored.size !== size || stored.checksums.toJSON().sha256 !== sha256)
        throw new Error("Existing package mismatch");
      continue;
    }
    const file = await fetch(releases + "/download/" + key, {redirect:"follow"});
    if (!file.ok || Number(file.headers.get("content-length")) !== size)
      throw new Error("Invalid package size");
    // R2 verifies the stream before committing it. Never overwrite an existing version.
    const written = await bucket.put(key, file.body, {sha256, onlyIf:{etagDoesNotMatch:"*"}});
    if (!written || written.size !== size) throw new Error("Retry mirror");
  }
  // Advertise the release only after all five checks pass, without racing a newer sync.
  const onlyIf = previous ? {etagMatches:previous.etag} : {etagDoesNotMatch:"*"};
  return !!await bucket.put(latest, raw, {onlyIf, customMetadata:{tag}});
}

export default {
  async fetch(request, env) {
    const key = new URL(request.url).pathname.slice(1);
    const [tag, name] = key.split("/");
    const validTag = version.test(tag) && key === tag + "/" + name;
    const bucket = env.PACKAGES;
    if (request.method === "POST" && validTag && name === "sync") {
      const {success} = await env.SYNC_LIMIT.limit({key:"sync"});
      if (!success) return new Response(null, {status:429});
      try {
        return new Response(null, {status:await mirror(bucket, tag) ? 204 : 409});
      } catch (error) {
        console.error(error.message);
        return new Response("Mirror not ready", {status:503});
      }
    }
    if (!["GET", "HEAD"].includes(request.method))
      return new Response(null, {status:405, headers:{Allow:"GET, HEAD"}});
    if (key !== latest && !(validTag && packages(tag).includes(name)))
      return new Response(null, {status:404});
    const file = request.method === "HEAD" ? await bucket.head(key) : await bucket.get(key);
    if (!file) return new Response(null, {status:404});
    return new Response(file.body ?? null, {
      headers: {
        "Content-Type": key === latest ? "application/json" : "application/octet-stream",
        "Content-Length": String(file.size),
        "Cache-Control": key === latest ? "no-store" : "public, max-age=86400, immutable",
        "ETag": file.httpEtag,
        "X-Content-Type-Options": "nosniff"
      }
    });
  }
};
