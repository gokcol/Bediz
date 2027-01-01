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
        // Inactive previews can keep lazy images offscreen indefinitely.
        images.forEach(i=>{i.loading='eager'});
        await Promise.all(images.map(i=>i.decode()));
        return {overflow:document.documentElement.scrollWidth-window.innerWidth,
                ids:[location.pathname,...[...document.querySelectorAll('[id]')].map(e=>location.pathname+'#'+e.id)],
                links:[...document.links].filter(a=>a.origin===location.origin&&!a.pathname.startsWith('/assets/')).map(a=>a.pathname+a.hash),
                h1:document.querySelectorAll('h1').length};
     });
     assert.equal(audit.h1,1);assert.ok(audit.overflow<=1,name+' overflow at '+width+': '+audit.overflow);
     audit.ids.forEach(i=>ids.add(i));audit.links.forEach(i=>links.add(i));
     assert.equal(await page.locator('footer a[href="https://gokcol.online/"]').count(),1);
     const activate=control=>width<=390?control.tap():control.click();
     if(name===''){
        const demos=page.locator('.demo');
        assert.equal(await demos.count(),4);
        for(const demo of await demos.all()){
          const controls=demo.locator('.choices button');
          const first=controls.first();
          for(const button of await controls.all()){
            await activate(button);
            assert.equal(await demo.getAttribute('data-state'),await button.getAttribute('data-value'));
            assert.equal(await demo.locator('[aria-pressed=true]').count(),1);
            assert.equal(await demo.locator('[role=status]').textContent(),await button.getAttribute('data-caption'));
            assert.ok(await button.evaluate(el=>el.scrollWidth<=el.clientWidth+1),await button.textContent());
            const state=await demo.getAttribute('data-state');
            if(await demo.locator('.screen').count()){
              assert.equal(await demo.locator('[data-picture]:visible').getAttribute('data-picture'),state);
            }else if(await demo.locator('.guide').count()){
              assert.equal(await demo.locator('.guide img:visible').count(),{walk:1,compare:2,story:6}[state]);
              const contained=await demo.locator('.book').evaluate(paper=>{
                const bounds=paper.getBoundingClientRect();
                return [...paper.querySelectorAll('img')].every(img=>{
                  const r=img.getBoundingClientRect();
                  return r.width===0 || (r.top>=bounds.top && r.bottom<=bounds.bottom && r.left>=bounds.left && r.right<=bounds.right);
                });
              });
              assert.ok(contained,'Clipped '+state+' album at '+width);
            }else if(await demo.locator('.panes').count()){
              assert.equal(await demo.locator('.pane:visible').count(),state==='grid'?4:2);
            }
          }
          await controls.last().press('ArrowRight');
          assert.equal(await first.getAttribute('aria-pressed'),'true');
        }
        if(!live && [1440,390,320].includes(width)){
          await page.evaluate(()=>document.activeElement.blur());
          await page.locator('.highlights').screenshot({path:path.join(dest,'highlights-'+width+'.png')});
        }
     }
     if(name==='features/'){
        const search=page.getByRole('searchbox');
        const hits=page.locator('.family li:not(.sample):visible');
        const total=await hits.count();
        assert.equal(total,45);
        assert.equal(await page.locator('.family').count(),9);
        for(const id of ['scroll','edit','video']){
          await activate(page.locator('aside a[href="#'+id+'"]'));
          await page.locator('aside a[aria-current="location"][href="#'+id+'"]').waitFor();
          assert.ok(await page.locator('#'+id+' h2').evaluate(heading=>{
            const rect=heading.getBoundingClientRect();
            return rect.top>=0 && rect.bottom<=innerHeight;
          }),id+' not in view at '+width);
        }
        for(const keyword of ['Panorama','OCR','Subtitles','PDF']){
          await activate(page.getByRole('button',{name:keyword,exact:true}));
          assert.equal(await search.inputValue(),keyword);
          assert.ok(await hits.count()>0 && await hits.count()<total);
          assert.ok((await hits.allTextContents()).join(' ').includes(keyword));
        }
        await search.fill('background removal');
        assert.equal(await hits.count(),1);
        await search.fill('no-such-feature-0000');
        assert.equal(await hits.count(),0);
        assert.ok(await page.getByText(/No matches/).isVisible());
        await activate(page.getByRole('button',{name:'Show all features'}));
        assert.equal(await hits.count(),total);
        await search.fill('Mac');
        await search.press('Escape');
        assert.equal(await hits.count(),total);
        await page.evaluate(()=>{location.hash=''});
     }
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
     if(!live && [1440,390].includes(width) && ['','features/','library/','annotations/','help/','download/'].includes(name)){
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
