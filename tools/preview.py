#!/usr/bin/env python3
"""Draws the engine's scenes on an HTML canvas, so the look can be checked without a phone.

    pip install playwright && playwright install chromium
    python tools/preview.py out.png
"""
import json, subprocess, sys
from playwright.sync_api import sync_playwright

run = subprocess.run(["cargo", "run", "-q", "--release", "-p", "maze-core", "--example", "scenes"], capture_output=True, text=True, check=True)
scenes = [json.loads(line) for line in run.stdout.splitlines()]

HTML = """<body style="margin:0;background:#26313d;display:grid;grid-template-columns:repeat(3,411px);gap:14px;padding:14px;width:1261px;font:600 14px sans-serif;color:#cdd6df">
<script>
const f=(b=>x=>(b.setInt32(0,x),b.getFloat32(0)))(new DataView(new ArrayBuffer(4)));
const hex=c=>`rgba(${c>>16&255},${c>>8&255},${c&255},${(c>>>24)/255})`;
const pic=id=>{const c=document.createElement('canvas');c.width=c.height=96;const g=c.getContext('2d');
  const l=g.createLinearGradient(0,0,96,96);const h=id<4?20:(id*67)%360;
  l.addColorStop(0,`hsl(${h} 80% 60%)`);l.addColorStop(1,`hsl(${h+(id<4?300:40)} 70% 35%)`);g.fillStyle=l;g.fillRect(0,0,96,96);
  if(id==2){g.fillStyle='#ffe2b0';g.beginPath();g.arc(48,52,20,0,7);g.fill()}return c};
for(const s of SCENES){
  const d=document.createElement('div');d.textContent=s.name;const c=document.createElement('canvas');const H=/open|nothing/.test(s.name)?840:280;c.width=822;c.height=2*H;c.style.cssText=`width:411px;height:${H}px;display:block;background:radial-gradient(circle at 30% 20%,#ffd9a0,transparent 45%),radial-gradient(circle at 80% 60%,#6fd0ff,transparent 50%),linear-gradient(#e9d5f5,#3c6c8c)`;
  d.append(c);document.body.append(d);const g=c.getContext('2d');g.scale(2,2);
  const text={},icon={};let p=s.prep,i=0;
  while(i<p.length){ if(p[i]==20){text[p[i+1]]=String.fromCharCode(...p.slice(i+3,i+3+p[i+2]));i+=3+p[i+2]}
    else if(p[i]==21){const w=p.slice(i+3,i+3+p[i+2]),P=new Path2D();let j=0;while(j<w.length){const v=w[j++],n=[2,2,4,6,0][v],a=w.slice(j,j+n).map(f);j+=n;
      [()=>P.moveTo(...a),()=>P.lineTo(...a),()=>P.quadraticCurveTo(...a),()=>P.bezierCurveTo(...a),()=>P.closePath()][v]()}icon[p[i+1]]=P;i+=3+p[i+2]} else i+=p[i]==22?4:p[i]==23?12:5 }
  const q=s.draw,rr=(k)=>{const[l,t,r,b,R]=q.slice(k,k+5).map(f);g.beginPath();g.roundRect(l,t,r-l,b-t,R)};
  const cut=(s,m)=>{if(g.measureText(s).width<=m)return s;while(s&&g.measureText(s+'…').width>m)s=s.slice(0,-1);return s+'…'};
  for(i=0;i<q.length;){switch(q[i]){
    case 1:g.save();i++;break; case 2:g.restore();i++;break;
    case 3:rr(i+1);g.clip();i+=6;break;
    case 4:{const[dx,dy,k,x,y]=q.slice(i+1,i+6).map(f);g.translate(dx+x,dy+y);g.scale(k,k);g.translate(-x,-y);i+=6;break}
    case 5:rr(i+1);g.fillStyle=hex(q[i+6]);g.fill();i+=7;break;
    case 6:{const[l,t,r,b,R,a]=q.slice(i+2,i+8).map(f);g.save();g.globalAlpha=a;g.beginPath();g.roundRect(l,t,r-l,b-t,R);g.clip();const z=Math.max(r-l,b-t);g.imageSmoothingEnabled=true;if(q[i+8])g.filter='grayscale(1)';g.drawImage(pic(q[i+1]),(l+r-z)/2,(t+b-z)/2,z,z);g.restore();i+=9;break}
    case 7:{const[x,y,z]=q.slice(i+2,i+5).map(f);g.save();g.translate(x,y);g.scale(z,z);g.fillStyle=hex(q[i+5]);g.fill(icon[q[i+1]]);g.restore();i+=6;break}
    case 8:{const[x,y,m,z]=q.slice(i+2,i+6).map(f);g.font=`${q[i+6]} ${z}px Roboto,"Noto Sans",sans-serif`;g.textAlign=['left','center','right'][q[i+7]];g.textBaseline='middle';g.fillStyle=hex(q[i+8]);g.fillText(cut(text[q[i+1]],m),x,y+z*.06);i+=9;break}
    case 9:{const[x,y,w]=q.slice(i+2,i+5).map(f),z=f(q[i+6]);g.font=`400 ${z}px Roboto,"Noto Sans",sans-serif`;g.textAlign='left';g.textBaseline='top';g.fillStyle=hex(q[i+7]);let ln='',n=0;
      for(const wd of text[q[i+1]].split(' ')){if(g.measureText(ln+wd).width>w){g.fillText(ln,x,y+3+n++*z*1.3);ln=''}ln+=wd+' '}g.fillText(ln,x,y+3+n*z*1.3);i+=8;break}
    case 10:{const[l,t,r,b,a,w,k]=q.slice(i+1,i+8).map(f);g.beginPath();g.arc((l+r)/2,(t+b)/2,(r-l)/2,a*Math.PI/180,(a+w)*Math.PI/180);g.lineWidth=k;g.lineCap='round';g.strokeStyle=hex(q[i+8]);g.stroke();i+=9;break}
    case 11:{const[x,y,rx,ry,k,a]=q.slice(i+1,i+7).map(f);g.save();g.globalAlpha=a;g.translate(x,y);g.scale(rx,ry);const G=g.createRadialGradient(0,0,0,0,0,1);[[0,1],[k,1],[k+(1-k)*.25,.84],[k+(1-k)*.5,.5],[k+(1-k)*.75,.16],[1,0]].forEach(([o,v])=>G.addColorStop(o,`rgba(0,0,0,${v})`));g.fillStyle=G;g.fillRect(-1,-1,2,2);g.restore();i+=7;break}
    case 12:{const[L,R,y,h,w,ph,k]=q.slice(i+1,i+8).map(f);g.beginPath();for(let x=L;x<=R;x+=1)g.lineTo(x,y+h*Math.sin(2*Math.PI*((x-L)/w-ph)));g.lineWidth=k;g.lineCap=g.lineJoin='round';g.strokeStyle=hex(q[i+8]);g.stroke();i+=9;break}
    case 13:{rr(i+1);g.fillStyle=hex(q[i+6]);g.fill();g.lineWidth=1;g.strokeStyle=`rgba(255,255,255,${.16*f(q[i+7])})`;g.stroke();i+=8;break}
    default:throw q[i]}}
  g.fillStyle='#000';g.beginPath();g.arc(s.name.startsWith('corner')?55.5:205.5,24,12,0,7);g.fill(); // the camera hole

}
</script>"""
with sync_playwright() as p:
    page = p.chromium.launch().new_page(viewport={"width": 1289, "height": 800})
    page.on("pageerror", lambda e: print("page error:", e))
    page.set_content(HTML.replace("SCENES", json.dumps(scenes), 1))
    page.screenshot(path=sys.argv[1] if len(sys.argv) > 1 else "preview.png", full_page=True)
