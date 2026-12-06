/** Bundled delivery host. Browser windows are reserved for login and explicit draft viewing. */
import {readFile,mkdir} from 'node:fs/promises';
import {randomUUID} from 'node:crypto';
import {unlink} from 'node:fs/promises';
import {deliverWechatWithRetry} from './retry-delivery.mjs';
import {resolve,join} from 'node:path';
import {createInterface} from 'node:readline';
import {chromium} from 'playwright-core';
import {deliverDraft,validateJob,validateResume} from './delivery.mjs';
import {atomicJson,lockJob,readJournal,replaceUnavailableDraft,recoverableDraftErrors} from './job-store.mjs';
import {deliverWeiboDraft,validateWeiboResume,WEIBO_HOME,isWeiboAuthenticated,waitForWeiboAuthentication} from './weibo-delivery.mjs';
import {deliverXDraft,validateXResume} from './x-delivery.mjs';
import {createXBrowserSession} from './x-browser-session.mjs';
import {createBrowserSession} from './browser-session.mjs';
import {showVerifiedDraft} from './view-draft.mjs';
const [jobFile,stateDirectory,...flags]=process.argv.slice(2);
if(!jobFile||!stateDirectory)throw Error('Usage: node scripts/wechat/run.mjs JOB_JSON PRIVATE_STATE_DIRECTORY');
const job=JSON.parse(await readFile(resolve(jobFile),'utf8'));
const digest=validateJob(job);
const platform=flags.includes('--platform=x')?'x':flags.includes('--platform=weibo')?'weibo':'wechat';
const adapter=platform==='x'?deliverXDraft:platform==='weibo'?deliverWeiboDraft:deliverWechatWithRetry;
const viewOnly=flags.includes('--view-only');
const validateCheckpoint=platform==='x'?validateXResume:platform==='weibo'?validateWeiboResume:validateResume;
const dir=resolve(stateDirectory);await mkdir(dir,{recursive:true,mode:0o700});
let release;
const controller=new AbortController();
process.once('SIGINT',()=>controller.abort());process.once('SIGTERM',()=>controller.abort());
const emit=value=>process.stdout.write(`${JSON.stringify(value)}\n`);
let session,delivering=true,checkpointPath,viewing=false;
async function viewConfirmedDraft(){
 if(viewing)throw Error('VIEW_IN_PROGRESS');
 viewing=true;
 try{
  const verified=await readJournal(checkpointPath);
  validateCheckpoint(verified,digest);
  await showVerifiedDraft(session,platform,verified);
 }finally{viewing=false;}
}
const input=createInterface({input:process.stdin});
input.on('line',line=>{
 if(line==='login')session?.confirmLogin?.();
 else if(line==='cancel'){controller.abort();session?.close();}
 else if(line==='view'&&!delivering)session?.show().catch(()=>emit({type:'view_error',message:'VIEW_UNAVAILABLE'}));
 else if(line==='view-notification'&&!delivering)void viewConfirmedDraft().then(
  ()=>emit({type:'view_ready'}),()=>emit({type:'view_error',message:'VIEW_UNAVAILABLE'})
 );
});
process.stdin.on('end',()=>{controller.abort();session?.close();});
try{
 release=await lockJob(dir,job.id);
 if(!viewOnly&&platform!=='wechat'&&flags.includes('--recreate'))await replaceUnavailableDraft(dir,job.id,digest);
 checkpointPath=join(dir,`${job.id}.json`);
 const journal=await readJournal(checkpointPath);validateCheckpoint(journal,digest);
 session=(platform==='x'?createXBrowserSession:createBrowserSession)({... (platform==='weibo'?{homeUrl:WEIBO_HOME,isAuthenticated:isWeiboAuthenticated,waitForAuthentication:waitForWeiboAuthentication}:{}),chromium,executablePath:process.env.NUTBOOK_CHROMIUM_EXECUTABLE||chromium.executablePath(),directory:dir,rememberLogin:flags.includes('--remember-login'),signal:controller.signal,progress:value=>emit({type:'progress',...value}),onMode:headless=>emit({type:'runtime_mode',headless})});
 if(viewOnly&&journal?.stage!=='verified')throw Error('VIEW_UNAVAILABLE');
 const context=await session.connect();
 if(viewOnly){
  await viewConfirmedDraft();
  delivering=false;emit({type:'view_ready'});
 }else{
  const result=await adapter({context,job,journal,signal:controller.signal,
   archive:async value=>{await atomicJson(join(dir,`${job.id}.previous-${randomUUID()}.json`),value);await unlink(checkpointPath);},
   checkpoint:value=>atomicJson(checkpointPath,value),progress:value=>emit({type:'progress',...value})
  });
  delivering=false;emit({type:'result',...result});
 }
 await session.waitForClose();
}catch(error){
 delivering=false;
 const message=String(error.message||error).split('\n')[0].replace(/https?:\/\/\S+/g,'[redacted URL]');
 const retained=await readJournal(join(dir,`${job.id}.json`)).catch(()=>null);
 const canRecreate=!controller.signal.aborted&&recoverableDraftErrors.has(message)&&retained?.digest===digest&&['editing','saved','verified'].includes(retained?.stage)&&!!retained?.editUrl;
 emit(viewOnly ? {type:'view_error',message:'VIEW_UNAVAILABLE'} : {type:'error',message,canRecreate,cancelled:controller.signal.aborted});process.exitCode=1;
 // Failed headless work stays hidden. The user can explicitly choose View to inspect it.
 if(!viewOnly&&session?.context&&!controller.signal.aborted)await session.waitForClose();
}finally{await session?.close();session?.dispose();input.close();await release?.();}
