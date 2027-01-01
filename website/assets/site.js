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

document.querySelectorAll('.tour').forEach(tour=>{
  const options=tour.querySelector('.switcher');
  const buttons=[...options.querySelectorAll('button')];
  const select=chosen=>{
    buttons.forEach(button=>{
      const active=button===chosen;
      button.setAttribute('aria-pressed',String(active));
      document.getElementById(button.getAttribute('aria-controls')).hidden=!active;
    });
  };
  buttons.forEach((button,index)=>{
    button.addEventListener('click',()=>select(button));
    button.addEventListener('keydown',event=>{
      const next={ArrowLeft:index-1,ArrowRight:index+1,Home:0,End:buttons.length-1}[event.key];
      if(next===undefined)return;
      event.preventDefault();
      const target=buttons[(next+buttons.length)%buttons.length];
      target.focus();
      select(target);
    });
  });
  select(buttons[0]);
  options.hidden=false;
});
