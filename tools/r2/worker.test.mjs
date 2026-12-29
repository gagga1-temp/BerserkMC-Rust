import {test} from "node:test";
import assert from "node:assert/strict";
import {createHash} from "node:crypto";
import worker from "./worker.mjs";

test("Only a complete verified GitHub release becomes the R2 update", async t => {
  const sha = data => createHash("sha256").update(data).digest("hex");
  const names = ["BerserkMC-Windows-x64.zip","BerserkMC-Linux-amd64.deb",
    "BerserkMC-Linux-x86_64.tar.gz","BerserkMC-macOS-Universal.tar.gz","berserkmc-0.1.17-1-x86_64.pkg.tar.zst"];
  const manifest = JSON.stringify({tag_name:"v0.1.17", assets:names.map(name =>
    ({name, size:name.length, digest:"sha256:"+sha(name)}))});
  const files = new Map();
  const env = {
    SYNC_LIMIT:{limit:async()=>({success:true})},
    PACKAGES:{
      head:async k=>files.get(k), get:async k=>files.get(k),
      async put(k,body,opt){
        const data = await new Response(body).text();
        if (opt.sha256) assert.equal(sha(data),opt.sha256);
        const file = {body:data,size:data.length,customMetadata:opt.customMetadata,
          checksums:{toJSON:()=>({sha256:sha(data)})}};
        files.set(k,file);
        return file;
      }
    }
  };
  let corrupt = true;
  t.mock.method(globalThis,"fetch",async url=>{
    const base="https://github.com/gagga1-temp/BerserkMC-Rust/releases/";
    if (url===base+"latest/download/update.json") return new Response(manifest);
    const name=names.find(n=>url===base+"download/v0.1.17/"+n);
    assert.ok(name);
    return new Response(corrupt && name===names[4] ? "X".repeat(name.length) : name,
      {headers:{"Content-Length":name.length}});
  });
  const call = (path, method="GET") => worker.fetch(new Request("https://updates.berserkmc.workers.dev/"+path,{method}),env);
  assert.equal((await call("v0.1.17/unknown.zip")).status,404);
  assert.equal((await call("v0.1.17/"+names[0],"PUT")).status,405);
  assert.equal((await call("v0.1.18/sync","POST")).status,409);
  t.mock.method(console,"error",()=>{});
  assert.equal((await call("v0.1.17/sync","POST")).status,503);
  assert.equal((await call("latest/update.json")).status,404);
  corrupt=false;
  assert.equal((await call("v0.1.17/sync","POST")).status,204);
  assert.equal(await (await call("latest/update.json")).text(),manifest);
  for(const name of names) assert.equal(await (await call("v0.1.17/"+name)).text(),name);
  assert.equal((await call("v0.1.16/sync","POST")).status,409);
  assert.equal((await call("v0.1.17/sync","POST")).status,204);
});
