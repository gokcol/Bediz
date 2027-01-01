const menu=document.querySelector('.menu'), nav=document.querySelector('#nav');
menu.hidden=false;
function toggle(state){
  menu.setAttribute('aria-expanded',String(state));
  nav.classList.toggle('expanded',state);
}
menu.addEventListener('click',()=>toggle(menu.getAttribute('aria-expanded')!=='true'));
document.addEventListener('keydown',event=>{
  if(event.key==='Escape'&&nav.classList.contains('expanded')){toggle(false);menu.focus()}
});
const clips=[...document.querySelectorAll('video')];
clips.forEach(clip=>clip.addEventListener('play',()=>clips.forEach(other=>{if(clip!==other)other.pause()})));

// Share keyboard, pointer and touch behavior across tours and layout previews.
document.querySelectorAll('.tour,.demo').forEach(container=>{
  const group=container.querySelector('.switcher,.choices');
  const buttons=[...group.querySelectorAll('button')];
  function activate(chosen){
    buttons.forEach(item=>{
      const active=item===chosen;
      item.setAttribute('aria-pressed',String(active));
      const target=item.getAttribute('aria-controls');
      if(target)document.getElementById(target).hidden=!active;
    });
    if(!chosen.dataset.value)return;
    container.dataset.state=chosen.dataset.value;
    container.querySelectorAll('[data-picture]').forEach(scene=>{
      scene.hidden=scene.dataset.picture!==chosen.dataset.value;
    });
    container.querySelector('[role=status]').textContent=chosen.dataset.caption;
  }
  buttons.forEach((button,i)=>{
    button.addEventListener('click',()=>activate(button));
    button.addEventListener('keydown',event=>{
      const next={ArrowLeft:i-1,ArrowRight:i+1,Home:0,End:buttons.length-1}[event.key];
      if(next===undefined)return;
      event.preventDefault();
      const target=buttons[(next+buttons.length)%buttons.length];
      target.focus();
      activate(target);
    });
  });
  activate(buttons[0]);
  group.hidden=false;
});

const finder=document.querySelector('.finder');
if(finder){
  const input=finder.querySelector('input');
  const summary=document.querySelector('.matches');
  const catalog=document.querySelector('.catalog');
  const normalize=value=>value.toLowerCase().replace(/[^a-z0-9]+/g,' ').trim();
  const sections=[...catalog.querySelectorAll('.family')].map(section=>{
    const group=normalize(section.querySelector('h2').textContent);
    const navLink=catalog.querySelector('a[href="#'+section.id+'"]');
    const tools=[...section.querySelectorAll('li:not(.sample)')].map(item=>({
      item, text:group+' '+normalize([...item.children].map(el=>el.textContent).join(' '))
    }));
    return {section,navLink,tools};
  });
  function filter(){
    const query=normalize(input.value);
    const words=query.split(' ');
    let matches=0;
    sections.forEach(({section,navLink,tools})=>{
      let count=0;
      tools.forEach(({item,text})=>{
        item.hidden=!words.every(word=>text.includes(word));
        if(!item.hidden)count++;
      });
      section.hidden=navLink.hidden=!count;
      matches+=count;
    });
    catalog.classList.toggle('filtered',!!query);
    catalog.classList.toggle('empty',!matches);
    summary.hidden=!query;
    summary.querySelector('strong').textContent=matches
      ? matches+(matches===1?' result':' results')
      : 'No matches. Try “scroll” or “video”.';
  }
  function search(value){
    input.value=value;
    filter();
    if(!value)input.focus({preventScroll:true});
  }
  input.addEventListener('input',filter);
  input.addEventListener('keydown',event=>{
    if(event.key==='Escape'){event.preventDefault();search('')}
  });
  finder.querySelectorAll('.queries button').forEach(button=>{
    button.addEventListener('click',()=>search(button.textContent));
  });
  summary.querySelector('button').addEventListener('click',()=>search(''));
  finder.hidden=false;
  function navigate(){
    const target=sections.find(s=>'#'+s.section.id===location.hash);
    if(target && target.section.hidden){
      input.value='';
      filter();
      target.section.scrollIntoView();
    }
    sections.forEach(s=>{
      if(s===target)s.navLink.setAttribute('aria-current','location');
      else s.navLink.removeAttribute('aria-current');
    });
  }
  input.value='';
  navigate();
  window.addEventListener('hashchange',navigate);
}
