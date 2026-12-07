import assert from 'node:assert/strict';
import {mkdirSync,mkdtempSync,readFileSync,rmSync,writeFileSync} from 'node:fs';
import {spawnSync} from 'node:child_process';
import {tmpdir} from 'node:os';
import {dirname,join,resolve} from 'node:path';
const workflow=readFileSync('.github/workflows/ci.yml','utf8');
const gate=workflow.slice(workflow.indexOf('  cross-platform-gate:'));
const windowsGate=workflow.slice(workflow.indexOf('  windows-compile:'),workflow.indexOf('  cross-platform-gate:'));
const lastRun=job=>job.slice(job.indexOf('        run: |')+'        run: |'.length).trim().split('\n').map(x=>x.trim()).join('\n');
assert(workflow.includes('cargo build --release --features tauri/custom-protocol'), 'native smoke must embed production frontend');
assert(workflow.includes('name: PR Windows release compile'), 'preserve existing required ruleset context');
assert(lastRun(gate).includes('"$WINDOWS" = success'));
assert.match(windowsGate,/if: \$\{\{ always\(\) && needs\.changes\.outputs\.scope == 'full' \}\}\s+needs: \[changes, windows-probe-build, windows-probe, windows-app-build, windows-runtime\]/);
assert.match(workflow,/  windows-app-build:\s+name: [^\n]+\s+needs: windows-probe\s/);
assert.match(workflow,/artifact-ids: \$\{\{ needs\.windows-probe-build\.outputs\.artifact-id \}\}/);
assert.match(workflow,/artifact-ids: \$\{\{ needs\.windows-app-build\.outputs\.artifact-id \}\}/);
if(process.platform!=='win32'){
 for(const [job,keys,context] of [
  [gate,['QUALITY','MACOS','WINDOWS'],{DETECTION:'success',SCOPE:'full'}],
  [windowsGate,['PROBE_BUILD','PROBE','APP_BUILD','RUNTIME'],{}],
 ]){
  const execute=env=>spawnSync('bash',['-e','-c',lastRun(job)],{env:{...process.env,...context,...env}}).status;
  const ready=Object.fromEntries(keys.map(key=>[key,'success']));
  assert.equal(execute(ready),0);
  for(const key of keys)for(const bad of ['failure','cancelled','skipped','neutral','', 'timed_out'])assert.notEqual(execute({...ready,[key]:bad}),0,`${key}=${bad} must block`);
 }
}
const fixture=mkdtempSync(join(tmpdir(),'nutbook-ci-artifact-'));
try {
 const script=resolve('scripts/windows-ci-artifact.mjs');
 const gitEnvironment={...process.env};
 const localGitVariables=spawnSync('git',['rev-parse','--local-env-vars'],{encoding:'utf8'});
 assert.equal(localGitVariables.status,0,localGitVariables.stderr||localGitVariables.error?.message);
 for(const name of localGitVariables.stdout.trim().split(/\s+/))delete gitEnvironment[name];
 const git=(...args)=>{
  const result=spawnSync('git',args,{cwd:fixture,encoding:'utf8',env:gitEnvironment});
  assert.equal(result.status,0,result.stderr||result.error?.message);
  return result.stdout.trim();
 };
 git('init','--quiet');
 git('-c','user.name=CI','-c','user.email=ci@example.invalid','-c','commit.gpgsign=false','commit','--quiet','--allow-empty','-m','fixture');
 const sha=git('rev-parse','HEAD');
 const sources=['examples/content_protocol_probe.exe','NUTBOOK.exe','nutbook-cli-bin.exe','export-templates/template.html','nbskill/SKILL.md','publishing-runtime/worker.js'];
 for(const name of sources){
  const path=join(fixture,'src-tauri','target','release',name);
  mkdirSync(dirname(path),{recursive:true});
  writeFileSync(path,name);
 }
 for(const [kind,file] of [['probe','content_protocol_probe.exe'],['app','NUTBOOK.exe']]){
  const directory=join(fixture,kind);
  const run=(mode,overrides={})=>spawnSync(process.execPath,[script,mode,kind,directory],{
   cwd:fixture,encoding:'utf8',env:{...gitEnvironment,GITHUB_SHA:sha,GITHUB_RUN_ID:'123',...overrides},
  });
  const stage=run('stage');assert.equal(stage.status,0,stage.stderr);
  const verify=run('verify');assert.equal(verify.status,0,verify.stderr);
  assert.notEqual(run('verify',{GITHUB_RUN_ID:'124'}).status,0,'cross-run artifact must fail');
  assert.notEqual(run('verify',{GITHUB_SHA:'0'.repeat(40)}).status,0,'different checkout SHA must fail');
  writeFileSync(join(directory,file),'changed bytes');
  assert.notEqual(run('verify').status,0,'changed bytes must fail');
 }
}finally{rmSync(fixture,{recursive:true,force:true});}
const smoke=readFileSync('scripts/windows-runtime-smoke.mjs','utf8');
assert(smoke.includes("assert.equal(process.platform,'win32'"));
assert(smoke.includes("assert(report.success"));
assert(smoke.includes("html-child-script"));
assert(smoke.includes("img.naturalWidth>0"));
assert(smoke.includes("saved-to-disk"));
assert(smoke.indexOf("await wait('save-settled'")<smoke.indexOf("await wait('tab-closed'"));
assert(smoke.includes('!isMarkdownTabDirty(tab)'));
assert(smoke.includes('report.failureState'));
assert(smoke.includes('browser-diagnostics.json'));
assert(smoke.includes('Network.loadingFailed'));
assert(smoke.includes('Target.setAutoAttach'));
assert(smoke.includes('debuggerAddress:'));
assert(smoke.includes('appProcess=spawn(binary,[md]'));
assert(smoke.includes('binarySubsystem,2'));
assert(smoke.includes('stable-cli-deployed'));
assert(!smoke.includes('NUTBOOK_STARTUP_TRACE'));
assert(smoke.includes('native-webview-debug-ready'));
assert(smoke.indexOf("await wait('stable-cli-deployed'")<smoke.indexOf("await wait('native-webview-debug-ready'"));
assert(smoke.includes('application-ipc-created'));
assert(smoke.includes('process-tree.json'));
assert(smoke.includes('report.hostHighIntegrity'));
assert(smoke.includes('setMachineOverride'));
assert(smoke.includes('policyBackups.reverse()'));
assert(!smoke.includes("setMachineOverride('AdditionalBrowserArguments','*'"));
assert(!smoke.includes("ms:edgeOptions':{binary,args:"));

assert(!smoke.includes('mockInvoke'));
assert(smoke.includes('archived-image-loaded'));
assert(smoke.includes('history-image-revoked'));
const historyPreview=readFileSync('src-tauri/src/core/document_versions/storage/preview.rs','utf8');
assert(historyPreview.includes('COREWEBVIEW2_HOST_RESOURCE_ACCESS_KIND_DENY_CORS'));
assert(historyPreview.includes('ClearVirtualHostNameToFolderMapping'));
assert(historyPreview.includes('http://nb-history-{id}.invalid'));
assert(historyPreview.includes('preview_browser_origin(&preview.server)'));
assert(historyPreview.includes('preview.server.canonical_root()'));
assert(historyPreview.includes('matches!(webview.label(), "main" | "settings-overlay")'));
assert(smoke.includes('[System.Windows.Forms.Clipboard]::SetImage'));
assert(smoke.includes('clipboard-png-loaded'));
assert(smoke.includes('.ProseMirror img:not(.ProseMirror-separator)'));
assert(smoke.includes('images.length===2&&images.every'));
assert(smoke.includes('pasted-png-persisted'));
assert(workflow.includes('--lib resource_capture_url_roundtrip_identity'));
assert(workflow.includes('test-content-resource-native.mjs --release --no-build'));
assert(workflow.includes('--bin NUTBOOK --bin nutbook-cli-bin'));
assert(workflow.includes('--example content_protocol_probe'));
const native=readFileSync('scripts/test-content-resource-native.mjs','utf8');
assert(native.includes("['darwin','win32']"));
assert(native.includes('report.fd.before>0'));
assert(native.includes("assert.equal(report.secureContext,true)"));
const release=readFileSync('.github/workflows/release-build.yml','utf8');
assert(release.indexOf('Install and smoke this exact Windows package')<release.indexOf('Stage installer and checksum'));
assert(workflow.includes('node scripts/test-windows-preview-adapter.mjs'));
const presentation=readFileSync('src-tauri/src/commands/native_presentation.rs','utf8');
assert(presentation.includes('ScopedContentServer::start_for_capture'));
const build=readFileSync('src-tauri/build.rs','utf8');
assert(build.includes('compile_for_everything'), 'tests/examples need the native manifest too');
assert(build.includes('new_without_app_manifest'), 'avoid embedding duplicate manifest in binaries');
assert(readFileSync('src-tauri/windows.manifest','utf8').includes('Microsoft.Windows.Common-Controls'));
assert(workflow.includes('name: windows-runtime-evidence-${{ github.run_attempt }}'), 'reruns must preserve each attempt without artifact name conflicts');
assert(release.includes('name: installed-windows-evidence-${{ github.run_attempt }}'));
assert(workflow.includes('actions/cache/save@v4'), 'failed native runs must retain expensive compile cache');
console.log('Cross-platform Gate rejects failed, skipped, cancelled and missing platform results');

const candidate=readFileSync('.github/workflows/release-preflight.yml','utf8');
const installed=readFileSync('scripts/smoke-installed-windows.ps1','utf8');
assert(candidate.includes('windows_package:'));
assert(candidate.includes('default: false'));
assert(candidate.includes('if: inputs.windows_package'));
assert(candidate.includes('cargo tauri build --bundles nsis'));
assert(candidate.includes('./scripts/smoke-installed-windows.ps1'));
assert(!candidate.includes('gh release '),'candidate acceptance cannot create or publish Releases');
assert(!candidate.includes('git tag '),'candidate acceptance cannot create tags');
assert(installed.includes('Refusing to overlay an existing installation'));
assert(installed.includes('installerSha256 = $beforeHash'));
assert(installed.includes('installedBytes ='));
assert(installed.includes('VersionInfo.ProductVersion'));
assert(installed.includes('node scripts/windows-runtime-smoke.mjs'));
assert.match(workflow, /cargo clean --release --manifest-path src-tauri\/Cargo.toml --package nutbook-backend/, 'Native Windows smoke must regenerate app assets while retaining dependency caches');

assert.doesNotMatch(workflow, /cargo build[^\n]*--bin NUTBOOK[^\n]*--example/, 'App and probe context generation must not race in the same OUT_DIR');
