const points=[[1,0],[0,-2],[0,3],[-4,0],[0,5]],buttons=[...document.querySelectorAll('button')];
function render(k){
buttons.forEach((b,i)=>b.setAttribute('aria-pressed',i*2+1===k));
document.querySelector('#ring').setAttribute('r',32*k+12);
let reds=0;
document.querySelector('#dots').innerHTML=points.map(([x,y],i)=>{
const red=y>=0&&i!==4;if(i<k&&red)reds++;
return '<g transform="translate('+x*32+' '+(-y*32)+')" opacity="'+(i<k?1:.32)+'">'+(red?'<path fill="#ac3824" d="M0 -12L11 9H-11Z"/>':'<circle fill="#225c94" r="10"/>')+'<text x="15" y="5">'+(i+1)+'</text></g>'}).join('');
document.querySelector('#vote').textContent='红 ▲ '+reds+' 票　蓝 ● '+(k-reds)+' 票';
document.querySelector('#votes').textContent='红方得票率 '+Number((reds*100/k).toFixed(1))+'% · 不是预测准确率。';
document.querySelector('#reason').textContent=['只听最近的一票，判为红色。','前三位依次投红、蓝、红，红方胜出。','新增一红一蓝。红方仍领先一票，分类没变。'][(k-1)/2];
}
buttons.forEach((b,i)=>b.onclick=()=>render(2*i+1));render(3);
