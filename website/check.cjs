// Run against the generated tree by default. The live option checks the public site.
const {chromium}=require('playwright'),assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path');
const lessons=require('./lessons.json');
const origin='https://bediz.gokcol.online';
const live=process.argv.includes('--live');
const dir=path.resolve(__dirname,'../dist/bediz-site');
const dest=path.resolve(__dirname,'../dist/website-check');
fs.mkdirSync(dest,{recursive:true});
async function run(){
const browser=await chromium.launch({executablePath:process.env.CHROME_BINARY});
try{
 const page=await browser.newPage({hasTouch:true});
 const errors=[];
 page.on('pageerror',err=>errors.push(err.message));
 page.on('response',r=>{if(r.status()>=400)errors.push(r.url())});
 await page.route('**/*',route=>{
  const url=new URL(route.request().url());
  if(url.origin!==origin)return route.abort();
  if(live)return route.continue();
  const target=path.join(dir,url.pathname,url.pathname.endsWith('/')?'index.html':'');
  if(!target.startsWith(dir+'/')||!fs.existsSync(target))return route.fulfill({status:404});
  return route.fulfill({path:target});
 });
 const ids=new Set(),links=new Set();
 for(const width of (live?[1280,390]:[1440,1024,860,768,390,320])){
   await page.setViewportSize({width,height:width<768?844:920});
   for(const name of ['','features/','library/','annotations/','help/','download/','releases/','privacy/','support/']){
     const res=await page.goto(origin+'/'+name,{waitUntil:'load'});
     assert.equal(res.status(),200);
     const audit=await page.evaluate(async()=>{
        const images=[...document.images];
        await Promise.all(images.map(i=>i.decode()));
        return {overflow:document.documentElement.scrollWidth-window.innerWidth,
                ids:[location.pathname,...[...document.querySelectorAll('[id]')].map(e=>location.pathname+'#'+e.id)],
                links:[...document.links].filter(a=>a.origin===location.origin&&!a.pathname.startsWith('/assets/')).map(a=>a.pathname+a.hash),
                h1:document.querySelectorAll('h1').length};
     });
     assert.equal(audit.h1,1);assert.ok(audit.overflow<=1,name+' overflow at '+width+': '+audit.overflow);
     audit.ids.forEach(i=>ids.add(i));audit.links.forEach(i=>links.add(i));
     assert.equal(await page.locator('footer a[href="https://gokcol.online/"]').count(),1);
     if(name==='library/'||name==='annotations/'){
        const options=page.locator('.switcher button');
        const count=await options.count();
        assert.equal(count,name==='library/'?4:5);
        for(let i=0;i<count;i++){
           if(width<=390)await options.nth(i).tap();
           else await options.nth(i).click();
           const shot=page.locator('.tour figure:visible .example');
           assert.equal(await shot.getAttribute('href'),await shot.locator('img').getAttribute('src'));
           assert.equal(await page.locator('.tour figure:visible').count(),1);
           assert.equal(await page.locator('.tour figure:visible').getAttribute('id'),await options.nth(i).getAttribute('aria-controls'));
        }
        const last=options.nth(count-1);
        await last.press('ArrowRight');
        assert.equal(await options.first().getAttribute('aria-pressed'),'true');
     }
     if(width===390 && name===''){
        await page.locator('.menu').tap();assert(await page.locator('nav').isVisible());
        await page.keyboard.press('Escape');assert(!await page.locator('nav').isVisible());
     }
     if(name==='help/'){
        assert.equal(await page.locator('#touch .gestures article').count(),3);
        await page.locator('a[href="#touch"]').first().tap();
        assert(page.url().endsWith('#touch'));
        if(!live && width===1440)await page.screenshot({path:path.join(dest,'touch.png')});
     }
     if(!live && [1440,390].includes(width) && ['','library/','annotations/','help/','download/'].includes(name)){
        await page.evaluate(()=>{document.activeElement.blur();window.scrollTo(0,0)});
        await page.screenshot({path:path.join(dest,(name.slice(0,-1)||'home')+'-'+width+'.png')});
     }
     if(live && name==='help/'&&width===1280) {
        const result=await page.evaluate(async()=>{
          for (const v of document.querySelectorAll('video')) {
            v.muted=true;
            await v.play();
            v.pause();
            if(!(v.duration>=20 && v.videoWidth===1440)) throw Error(v.src);
          }
          return document.querySelectorAll('video').length;
        });
        assert.equal(result,lessons.length);
     }
   }
   console.log('9 pages OK at',width);
 }
 for(const item of links) assert(ids.has(item),item);
 assert.deepEqual(errors,[]);
 console.log('All internal links and section targets passed.');
}finally{await browser.close()}
}
run().catch(e=>{console.error(e);process.exitCode=1});
