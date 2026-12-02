import assert from "node:assert/strict";
import { mkdtemp, mkdir, writeFile, readFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { spawn } from "node:child_process";

// An actual local ACP transport peer exercises reverse requests, ID collisions,
// nonexistent input paths, and file-scoped permissions without a model call.
const root = await mkdtemp(join(tmpdir(), "nuts-acp-test-"));
try {
  const output = join(root, "rounds", "one", "draft.md");
  await mkdir(join(root, "rounds", "one"), { recursive: true });
  const context = join(root, "context.json");
  await writeFile(context, '{"source":"synthetic test"}');
  const module = join(root, "fake-agent.mjs");
  await writeFile(join(root, "scenario.json"), JSON.stringify({ output }));
  await writeFile(module, `
    import http from 'node:http';
    import fs from 'node:fs';
    const {output}=JSON.parse(fs.readFileSync('scenario.json','utf8'));
    let stream, promptId, step=0;const decisions=[];
    const send=value=>stream.write('data: '+JSON.stringify(value)+'\\n\\n');
    const ask=(name,path)=>send({jsonrpc:'2.0',id:4,method:'session/request_permission',params:{sessionId:'test-session',toolCall:{toolCallId:'call-'+step,rawInput:{file_path:path},_meta:{'codebuddy.ai/toolName':name}}}});
    const server=http.createServer(async(req,res)=>{
      let text='';for await(const data of req)text+=data;
      const b=text?JSON.parse(text):{};
      if(req.url==='/api/v1/acp/connect'){res.setHeader('Content-Type','application/json');res.end(JSON.stringify({connectionId:'test'}));return;}
      if('result' in b){
        decisions.push(b.result.outcome.optionId);res.writeHead(202);res.end();step++;
        if(step===1)ask('Write',output);
        else if(step===2){fs.writeFileSync(output,'# Verified draft');ask('Read',output);}
        else {fs.writeFileSync('decisions.json',JSON.stringify(decisions));send({jsonrpc:'2.0',id:promptId,result:{stopReason:'end_turn',_meta:{'codebuddy.ai/outcome':'SUCCESS'}}});stream.end();}
        return;
      }
      res.setHeader('Content-Type','text/event-stream');
      if(b.method==='session/prompt'){stream=res;promptId=b.id;ask('Read',process.cwd()+'/missing-parent/draft.md');return;}
      const result=b.method==='initialize'?{protocolVersion:1}:b.method==='_codebuddy.ai/getUserInfo'?{userInfo:{userId:'synthetic'}}:{sessionId:'test-session'};
      res.end('data: '+JSON.stringify({jsonrpc:'2.0',id:b.id,result})+'\\n\\n');
    });
    const port=Number(process.argv[process.argv.indexOf('--port')+1]);
    server.listen(port,'127.0.0.1',()=>console.log('http://127.0.0.1:'+port+'/?password=local-test-only'));
  `);
  const child = spawn(process.execPath, [resolve("src-tauri/src/core/nuts/agent_bridge.mjs")], { stdio: ["pipe", "pipe", "pipe"] });
  const config = { mode: "dispatch", module, product: context, profile: join(root, "profile"), home: join(root, "home"), workspace: root, context, output };
  child.stdin.end(JSON.stringify(config) + "\n");
  let stdout = "", stderr = "";
  child.stdout.on("data", data => { stdout += data; });
  child.stderr.on("data", data => { stderr += data; });
  const timer = setTimeout(() => child.kill("SIGTERM"), 15_000);
  const code = await new Promise(done => child.on("exit", done)); clearTimeout(timer);
  assert.equal(code, 0, stdout + stderr);
  const events = stdout.trim().split("\n").map(line => JSON.parse(line));
  assert.ok(events.some(event => event.stage === "permission_denied"));
  assert.ok(events.some(event => event.type === "complete"));
  assert.ok(!events.some(event => event.type === "error"));
  assert.equal(await readFile(output, "utf8"), "# Verified draft");
  assert.deepEqual(JSON.parse(await readFile(join(root, "decisions.json"), "utf8")), ["reject", "allow", "allow"]);
  console.log("ACP transport passed: missing parent rejected without throwing, file permissions recover, response/request IDs remain distinct");
} finally { await rm(root, { recursive: true, force: true }); }
