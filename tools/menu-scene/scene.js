/* The table of the main menu: its light, wood, watch and clockwork, calculated from
 * upstream's own menu-background.png, main-menu.png and single-player.png.
 *
 * This is the calculation of the browser draft that the look was accepted from.
 * Nothing in it is a matter of taste to be tidied up: other numbers are another
 * picture. export.py runs it in a headless browser and layers.js cuts the result
 * into the files the engine loads. Coordinates are pixels of the 1672x941 picture. */
const load=s=>new Promise(r=>{const i=new Image();i.onload=()=>r(i);i.src=s});
const mk=(w,h)=>{const c=document.createElement("canvas");c.width=Math.round(w);c.height=Math.round(h);return c};
const clamp=(v,a,b)=>v<a?a:v>b?b:v, sst=(a,b,v)=>{v=clamp((v-a)/(b-a),0,1);return v*v*(3-2*v)};
// all light is added and multiplied in linear light, not in screen values
const LIN=Float32Array.from({length:256},(_,i)=>Math.pow(i/255,2.2));
const ENC=Uint8ClampedArray.from({length:4097},(_,i)=>Math.round(255*Math.pow(i/4096,1/2.2)));
const enc=v=>ENC[v<=0?0:v>=1?4096:(v*4096)|0];
const rnd=s=>()=>{s|=0;s=s+0x6D2B79F5|0;let t=Math.imul(s^s>>>15,1|s);t=t+Math.imul(t^t>>>7,61|t)^t;return((t^t>>>14)>>>0)/4294967296};

let bg,mm,plaque,Wb,ox,Lx,Rx,scene,px,wood,dial,g;
const PW=1672,PH=941,T0=576,TR=PH-T0;            // picture size, first row of the table, table rows

function makePlaque(){           // the wooden stand, cut out of today's picture
  const c=mk(720,941),x=c.getContext("2d");
  x.filter="blur(2px)";x.fillStyle="#fff";
  x.beginPath();x.roundRect(48,15,632,786,34);x.fill();
  x.beginPath();x.ellipse(364,862,344,72,0,0,7);x.fill();
  x.beginPath();x.ellipse(364,830,300,60,0,0,7);x.fill();
  x.filter="none";x.globalCompositeOperation="source-in";
  x.drawImage(mm,476,0,720,941,0,0,720,941);
  const m=mk(720,941),y=m.getContext("2d");
  y.translate(727,0);y.scale(-1,1);y.drawImage(c,0,0);y.setTransform(1,0,0,1,0,0);
  y.globalCompositeOperation="destination-in";y.filter="blur(7px)";y.fillStyle="#fff";
  y.fillRect(-20,655,190,290);
  x.globalCompositeOperation="source-over";x.drawImage(m,0,0);
  return c;
}
function putFront(){             // the gun lies on the stand, the blade lies in front of it, as in the game of 2001
  const c=mk(720,PH),x=c.getContext("2d");x.drawImage(plaque,0,0);
  const px0=Wb/2-364,lay=(names,dx,soft)=>{const m=cut(names,.8),t=m.getContext("2d");
    const s=mk(PW,PH),q=s.getContext("2d");q.fillStyle="#040201";q.drawImage(m,0,0);q.globalCompositeOperation="source-in";q.fillRect(0,0,PW,PH);
    t.globalCompositeOperation="source-in";t.drawImage(dial.clean,0,0);
    x.globalCompositeOperation="source-atop";
    for(const [ox,oy,b,a] of soft){x.filter="blur("+b+"px)";x.globalAlpha=a;x.drawImage(s,dx-px0+ox,DY+oy);}
    x.filter="none";x.globalAlpha=1;x.drawImage(m,dx-px0,DY);};
  lay(["gun"],Lx,[[16,26,15,.62],[7,11,5,.6]]);lay(["dagger"],Rx,[[-4,5,5,.5]]);
  return c;
}

/* ---------- outlines of the things on the table (coordinates of the picture) ---------- */
const OUT={
 lamp:[[205,560],[205,580],[206,592],[204,600],[198,607],[186,614],[170,620],[150,626],[139,630],[134,635],[138,641],[150,645],[175,647],[205,648],[235,647],[280,645],[280,619],[262,616],[248,610],[236,602],[231,592],[232,580],[233,560]],
 machine:[[281,540],[475,540],[475,626],[482,626],[489,634],[491,642],[488,652],[481,656],[475,655],[476,680],[474,689],[452,691],[271,691],[270,650],[270,625],[281,623]],
 gun:[[17,760],[18,752],[22,744],[32,739],[45,736],[60,730],[80,717],[100,710],[122,699],[140,692],[158,689],[166,683],[175,677],[190,676],[205,675],[222,669],[229,667],[230,661],[240,656],[255,651.5],[278,651],[285,649],[295,642],[305,636],[318,632],[330,627],[342,619],[346,621],[341,632],[340,637],[344,640],[352,647],[372,650],[390,653],[403,655],[412,654],[420,653.5],[428,657],[438,655.5],[447,657],[453,665],[455,675],[454,684],[460,686],[480,689],[500,693],[520,696],[540,700],[556,703],[580,708],[600,711],[612,712.5],[622,714],[630,724],[633,736],[632,750],[627,761],[618,767],[608,768],[602,767],[597,771],[593,777],[586,779],[583,784],[575,788],[567,785],[561,776],[560,768],[540,766],[520,764],[500,761],[480,758],[460,755],[440,752],[422,749],[419,758],[414,760],[402,757],[400,761],[388,763],[384,766],[375,771],[360,773],[340,771],[320,768],[300,763],[285,753],[279,747],[263,740],[258,743],[245,755],[228,765],[210,772],[192,773],[178,769],[170,761],[170,752],[160,755],[145,761],[130,769],[115,778],[100,787],[88,794],[78,798],[66,798],[55,796],[42,798],[30,792],[21,783],[16,772]],
 watch:[[225,823],[227,813],[230,805],[234,797],[246,790],[265,785],[290,781.5],[315,781],[340,783],[362,789],[378,797],[385,805],[388,814],[389,818],[398,818.5],[403,826],[399,835],[388,839],[380,842],[368,847],[345,854],[320,859],[295,860],[270,857],[250,851],[236,844],[228,836]],
 stand:[[1281,576],[1290,569],[1302,567],[1310,570],[1314,540],[1342,540],[1343,564],[1360,565],[1372,570],[1380,576],[1390,571],[1393,585],[1378,593],[1355,599],[1330,603],[1300,604],[1276,603],[1272,597],[1284,592],[1281,585]],
 leg1:[[1281,599],[1294,603],[1284,613],[1280,621],[1269,631],[1260,639],[1254,650],[1251,661],[1243,666],[1233,664],[1230,656],[1235,648],[1241,640],[1243,632],[1252,621],[1263,611],[1272,605]],
 leg2:[[1306,602],[1327,602],[1324,612],[1325,625],[1319,640],[1318,655],[1313,665],[1315,680],[1310,690],[1300,691],[1292,686],[1291,677],[1295,666],[1294,650],[1297,636],[1302,625],[1301,612]],
 leg3:[[1292,616],[1300,622],[1297,640],[1297,655],[1293,662],[1287,658],[1284,650],[1287,640],[1285,628]],
 leg4:[[1337,601],[1358,600],[1361,612],[1367,622],[1365,635],[1359,641],[1362,650],[1361,658],[1350,660],[1344,653],[1346,642],[1343,630],[1345,618],[1341,608]],
 leg5:[[1361,595],[1381,591],[1388,600],[1387,615],[1384,626],[1379,621],[1369,612],[1362,604]],
 skull:[[1384,540],[1384,576],[1386,590],[1387,605],[1384,620],[1379,635],[1376,650],[1378,665],[1385,679],[1394,687],[1400,693],[1397,705],[1393,712],[1392,721],[1395,731],[1404,735],[1414,737],[1430,742],[1440,745],[1455,746],[1470,744],[1490,746],[1505,743],[1518,735],[1523,729],[1540,731],[1560,731],[1575,728],[1600,728],[1612,716],[1621,703],[1629,690],[1632,672],[1634,655],[1641,640],[1646,620],[1648,590],[1649,540]],
 dagger:[[1203,941],[1215,929],[1240,909],[1270,889],[1300,871],[1330,857],[1350,847],[1370,834],[1390,817],[1400,813],[1420,811],[1435,811],[1450,802],[1463,797],[1450,799],[1430,794],[1410,789],[1400,794],[1392,801],[1380,798],[1374,791],[1374,781],[1376,775],[1385,767],[1395,765],[1420,769],[1450,774],[1475,779],[1487,780],[1489,774],[1500,765],[1512,763],[1520,761],[1540,747],[1560,736],[1575,727],[1590,720],[1605,716],[1612,712],[1625,709],[1636,708],[1644,713],[1645,722],[1638,730],[1629,734],[1621,752],[1606,758],[1591,766],[1576,776],[1561,786],[1555,796],[1575,802],[1595,809],[1612,817],[1618,822],[1618,836],[1611,843],[1595,848],[1575,849],[1555,846],[1550,838],[1553,829],[1540,823],[1520,816],[1509,816],[1480,823],[1482,827],[1500,838],[1480,850],[1450,864],[1420,880],[1380,901],[1340,918],[1300,932],[1272,941]]
};
const CHAIN=[[398,823],[406,826],[409,835],[407,845],[399,852],[394,858],[388,866],[382,871],[386,876],[394,878],[404,878],[416,880],[430,883],[444,886],[458,889],[474,889],[486,887],[497,884],[505,882],[515,886],[525,891],[523,900],[512,907],[503,912],[497,911]];
const outline=(x,p)=>{x.beginPath();p.forEach((q,i)=>i?x.lineTo(...q):x.moveTo(...q));x.closePath();};
function cut(names,blur){        // soft-edged silhouettes of the named things
  const c=mk(PW,PH),x=c.getContext("2d",{willReadFrequently:true});x.fillStyle="#fff";if(blur)x.filter="blur("+blur+"px)";
  for(const n of names){outline(x,OUT[n]);x.fill();}
  if(names.includes("leg1")){x.strokeStyle="#fff";x.lineWidth=2.4;x.beginPath();x.moveTo(1267,574);x.lineTo(1270,587);x.lineTo(1285,595);x.stroke();}
  return c;
}
const LEGS=["stand","leg1","leg2","leg3","leg4","leg5"];

/* ---------- the table: real wood with its light taken out, then lit again ---------- */
// camera read from the picture: horizon at y=300 of the picture, focal length 1690 px, height above the table = 1
const DY=30,YH=300+DY,FL=1690;
function gaussRows(a,w,h,s){     // vertical blur, normalised at the ends
  const r=Math.ceil(s*2.6),k=[];for(let i=-r;i<=r;i++)k.push(Math.exp(-i*i/(2*s*s)));
  const o=new Float32Array(a.length);
  for(let y=0;y<h;y++){let n=0;for(let i=-r;i<=r;i++){const q=y+i;if(q<0||q>=h)continue;const f=k[i+r];n+=f;for(let x=0;x<w;x++)o[y*w+x]+=a[q*w+x]*f;}
    for(let x=0;x<w;x++)o[y*w+x]/=n;}
  return o;
}
function gaussCols(a,w,h,s){
  const r=Math.ceil(s*2.6),k=[];for(let i=-r;i<=r;i++)k.push(Math.exp(-i*i/(2*s*s)));
  const o=new Float32Array(a.length);
  for(let x=0;x<w;x++){let n=0;for(let i=-r;i<=r;i++){const q=x+i;if(q<0||q>=w)continue;const f=k[i+r];n+=f;for(let y=0;y<h;y++)o[y*w+x]+=a[y*w+q]*f;}
    for(let y=0;y<h;y++)o[y*w+x]/=n;}
  return o;
}
function makeWood(){
  const X0=655,HW=450,d=px.data,N=PW*TR,E=2e-4,Y=new Float32Array(N);
  for(let i=0,j=T0*PW*4;i<N;i++,j+=4)Y[i]=.2126*LIN[d[j]]+.7152*LIN[d[j+1]]+.0722*LIN[d[j+2]];
  // where things stand on the wood, the light is read only from the wood beside them
  const mc=cut([...Object.keys(OUT)],0),mx=mc.getContext("2d");mx.strokeStyle="#fff";mx.lineJoin="round";mx.lineWidth=9;
  for(const n in OUT){outline(mx,OUT[n]);mx.stroke();}
  mx.lineWidth=24;mx.beginPath();CHAIN.forEach((q,i)=>i?mx.lineTo(...q):mx.moveTo(...q));mx.stroke();
  const md=mx.getImageData(0,T0,PW,TR).data,W=new Float32Array(N),V=new Float32Array(N);
  for(let i=0;i<N;i++){W[i]=1-md[i*4+3]/255+1e-4;V[i]=Y[i]*W[i];}
  const a=gaussCols(gaussRows(V,PW,TR,12),PW,TR,30),b=gaussCols(gaussRows(W,PW,TR,12),PW,TR,30),P=new Float32Array(N);
  for(let i=0;i<N;i++){const l=a[i]/b[i];P[i]=clamp((Y[i]+E)/(l+E),.05,4.5);}
  // a painted reflection of the grip that no longer fits the light: wood of the same board instead
  for(let y=794;y<866;y++)for(let x=44;x<140;x++){const e=sst(0,12,Math.min(x-44,139-x))*sst(0,7,Math.min(y-794,865-y))*W[(y-T0)*PW+x];const k=(y-T0)*PW+x;P[k]=P[k]*(1-e)+P[(y-T0)*PW+x+680]*e;}
  const D2=new Float32Array(HW*2*TR);               // free boards of the middle, also turned end to end
  for(let y=0;y<TR;y++)for(let x=0;x<HW;x++){const v=P[y*PW+X0+x];D2[y*2*HW+x]=v;D2[y*2*HW+2*HW-1-x]=v;}
  // colour of dark and light grain, read from the free boards
  const nb=14,s=new Float32Array(nb*4),bin=t=>clamp((Math.log(t)+2.2)/3.4*(nb-1),0,nb-1.001);
  for(let y=20;y<TR-10;y++)for(let x=700;x<1000;x++){const i=y*PW+x,j=(i+T0*PW)*4,q=Math.round(bin(P[i]))*4;for(let c=0;c<3;c++)s[q+c]+=LIN[d[j+c]];s[q+3]+=Y[i];}
  const hue=new Float32Array(nb*3);for(let q=0;q<nb;q++)for(let c=0;c<3;c++)hue[q*3+c]=s[q*4+3]>0?s[q*4+c]/s[q*4+3]:[1.9,.85,.25][c];
  // painted things keep their own light: how much of each point belongs to a thing
  const od=cut(Object.keys(OUT),.8).getContext("2d").getImageData(0,T0,PW,TR).data,A=new Float32Array(N);
  for(let i=0;i<N;i++)A[i]=od[i*4+3]/255;
  const cc=mk(PW,PH),cx=cc.getContext("2d",{willReadFrequently:true});cx.filter="blur(2px)";cx.lineWidth=20;cx.lineCap=cx.lineJoin="round";cx.beginPath();CHAIN.forEach((q,i)=>i?cx.lineTo(...q):cx.moveTo(...q));cx.stroke();
  const cd=cx.getImageData(0,T0,PW,TR).data,C=new Float32Array(N);
  for(let i=0;i<N;i++){const k=cd[i*4+3]/255;if(k){C[i]=k*sst(1.15,2.1,(Y[i]+E)/(a[i]/b[i]+E));A[i]=Math.max(A[i],C[i]);P[i]=P[i]*(1-k)+k*Math.min(P[i],1.1);}}
  const h0=[0,1,2].map(c=>{let q=0,n=0;for(let i=0;i<nb;i++){q+=s[i*4+c];n+=s[i*4+3];}return q/n;});
  return {SW:HW*2,HW,D:D2,P,A,C,hue,bin,nb,h0};
}
const BANDS=[576,612,658,685,710,785,885,941].map(v=>v-T0);     // boards: seams between them are real joints
function grow(T,w,from,to,dir,ov0,seed){  // continue the grain from a known edge, piece by piece, along the least visible cut
  const {SW,HW,D}=wood,R=rnd(seed),lg=v=>Math.log(v+.05);
  for(let b=0;b+1<BANDS.length;b++){
    const y0=BANDS[b],y1=BANDS[b+1];let pos=from,ov=ov0;const used=new Float32Array(HW),at=s=>s<HW?s:2*HW-1-s;
    while(dir>0?pos<to:pos>to){
      const n=Math.round(150+R()*120);let best=1e9,bs=0;
      for(let t=0;t<34;t++){const s=Math.floor(R()*(HW-n))+(t&1?HW:0),a=dir>0?pos-ov:pos;let c=0;
        for(let y=y0;y<y1;y+=2)for(let i=0;i<ov;i+=2){const q=lg(T[y*w+a+i])-lg(D[y*SW+s+(dir>0?i:n-ov+i)]);c+=q*q;}
        c/=(y1-y0)*ov;let u=0;for(let i=0;i<n;i+=5)u+=used[at(s+i)];c*=1+2.5*u/(n/5);
        if(c<best){best=c;bs=s;}}
      for(let i=0;i<n;i++)used[at(bs+i)]++;
      const a=dir>0?pos-ov:pos-(n-ov),A=dir>0?pos-ov:pos,so=dir>0?0:n-ov,h=y1-y0,cost=new Float32Array(h*ov);
      for(let y=0;y<h;y++)for(let i=0;i<ov;i++){const q=lg(T[(y+y0)*w+A+i])-lg(D[(y+y0)*SW+bs+so+i]);let p=0;
        if(y){p=1e9;for(let j=-3;j<=3;j++)if(i+j>=0&&i+j<ov)p=Math.min(p,cost[(y-1)*ov+i+j]+.02*Math.abs(j));}
        cost[y*ov+i]=q*q+p;}
      let i=0;for(let j=1;j<ov;j++)if(cost[(h-1)*ov+j]<cost[(h-1)*ov+i])i=j;
      for(let y=h-1;y>=0;y--){
        for(let c=0;c<n;c++){const X=a+c;if(X<0||X>=w)continue;const o=X-A,e=dir>0?clamp((o-i)/2+.5,0,1):clamp((i-o)/2+.5,0,1),k=(y+y0)*w+X;
          if(e>0)T[k]=T[k]*(1-e)+D[(y+y0)*SW+bs+c]*e;}
        if(y){let bj=i;for(let j=-3;j<=3;j++)if(i+j>=0&&i+j<ov&&cost[(y-1)*ov+i+j]+.02*Math.abs(j)<cost[(y-1)*ov+bj]+.02*Math.abs(bj-i))bj=i+j;i=bj;}
      }
      pos+=dir*(n-ov);ov=44;
    }
  }
}
// the lamp: the bulbs light the table from under the shade, the glass around them glows too.
// the orb: a glowing ball in a cup, the cup keeps its own shadow around the foot.
const LIGHTS={
  lamp:{at:[218,641],pts:[[-.27,.80,0],[0,.92,.12],[.27,.80,-.1]],hue:[1,.54,.185],I:1.35,gloss:.40,shine:[1,.44,.115]},
  orb:{at:[1322,672],pts:[[-.13,1.0,0],[0,1.12,0],[.13,1.0,0]],hue:[.06,.16,1],I:.42,gloss:.8,shine:[.07,.15,1]}};
const ROOM={x:.9,z:3.1,h:2.0,I:.40,hue:[1,.70,.42],flat:.010};
const ALB=[.235,.108,.040],EXPO=5.2;
function lightTable(){           // irradiance and gloss of both lights on the table, with shadows; half size
  const w=Math.ceil(Wb/2)+1,h=Math.ceil((PH-T0-DY)/2)+1,H=Math.ceil(PH/2),cx=Wb/2;
  const layer=(f,blur)=>{const c=mk(w,H),x=c.getContext("2d",{willReadFrequently:true});x.filter="blur("+blur+"px)";x.setTransform(.5,0,0,.5,0,0);f(x);const d=x.getImageData(0,0,w,H).data,o=new Float32Array(w*H);for(let i=0;i<o.length;i++)o[i]=d[i*4+3]/255;return o;};
  const L=(x,n)=>{x.save();x.translate(Lx,DY);for(const k of n){outline(x,OUT[k]);x.fill();}x.restore();},R=(x,n)=>{x.save();x.translate(Rx,DY);for(const k of n){outline(x,OUT[k]);x.fill();}x.restore();};
  const base=x=>{x.beginPath();x.ellipse(cx,862,344,72,0,0,7);x.fill();x.beginPath();x.ellipse(cx,830,300,60,0,0,7);x.fill();};
  // tall things stand upright at their distance and throw their outline on the table
  const tall=[
    {z:4.42,m:layer(x=>{x.save();x.translate(Lx,DY);x.fillRect(272,430,203,261);x.beginPath();x.moveTo(318,430);x.lineTo(345,340);x.lineTo(412,340);x.lineTo(440,430);x.fill();x.restore();},2)},
    {z:3.02,m:layer(x=>{x.beginPath();x.roundRect(cx-314,15,632,786,34);x.fill();},2)},
    {z:4.0,m:layer(x=>{x.save();x.translate(Rx,DY);x.beginPath();x.ellipse(1520,612,130,128,0,0,7);x.fill();x.restore();R(x,["skull"]);},2)},
    {z:4.5,m:layer(x=>{x.save();x.translate(Rx,DY);x.fillRect(1306,390,34,190);x.beginPath();x.ellipse(1330,365,86,26,0,0,7);x.fill();x.restore();R(x,LEGS);},1.5)}];
  // low things: outline and height above the table
  const low=[{h:.115,m:layer(x=>L(x,["gun"]),1)},{h:.062,m:layer(x=>L(x,["watch"]),1)},{h:.035,m:layer(x=>R(x,["dagger"]),1)},{h:.10,m:layer(base,1)},
    {h:.02,m:layer(x=>{x.save();x.translate(Lx,DY);x.lineWidth=7;x.lineJoin="round";x.beginPath();CHAIN.forEach((q,i)=>i?x.lineTo(...q):x.moveTo(...q));x.stroke();x.restore();},1)}];
  const near=layer(x=>{L(x,["lamp","machine","gun","watch"]);R(x,[...LEGS,"skull","dagger"]);base(x);},5),far=layer(x=>{L(x,["lamp","machine","gun","watch"]);R(x,[...LEGS,"skull","dagger"]);base(x);},14);
  const at=(m,X,Y)=>{X=X/2|0;Y=Y/2|0;return X<0||Y<0||X>=w||Y>=H?0:m[Y*w+X];};
  const o={w,h,ld:new Float32Array(w*h),ls:new Float32Array(w*h),od:new Float32Array(w*h),os:new Float32Array(w*h),room:new Float32Array(w*h),ao:new Float32Array(w*h)};
  const src=(l,G)=>{const z=FL/(l.at[1]+DY-YH),x=(l.at[0]+G-cx)*z/FL;return l.pts.map(p=>({x:x+p[0],h:p[1],z:z+p[2],x0:x,z0:z}));};
  const SL=src(LIGHTS.lamp,Lx),SO=src(LIGHTS.orb,Rx);
  const lobe=(s2,m)=>Math.exp(-s2/(2*m*m))/(2*Math.PI*m*m);
  for(let j=0;j<h;j++){const Y=T0+DY+j*2+.5,z=FL/(Y-YH);
    for(let i=0;i<w;i++){const X=i*2+.5,x=(X-cx)*z/FL,k=j*w+i,vl=1/Math.hypot(x,1,z),vy=vl;
      const one=(S,orb)=>{let df=0,sp=0;for(const s of S){
        const dx=s.x-x,dz=s.z-z,r2=dx*dx+dz*dz+s.h*s.h,r=Math.sqrt(r2),d=Math.hypot(s.x0-x,s.z0-z);let v=1;
        for(const b of tall){if(orb&&b===tall[3]||!orb&&b===tall[3]&&0)continue;const t=(b.z-s.z)/(z-s.z);if(!(t>0&&t<1))continue;
          const bx=s.x+(x-s.x)*t,bh=s.h*(1-t);v*=1-.93*at(b.m,cx+bx*FL/b.z,YH+(1-bh)*FL/b.z);}
        const D=Math.hypot(dx,dz)||1e-3;let sh=0;
        for(const b of low){const m=b.h*D/s.h;if(at(near,X,Y)>.98)break;for(let q=1;q<=6;q++){const e=m*(q-.4)/6,gx=x+dx/D*e,gz=z+dz/D*e;sh=Math.max(sh,at(b.m,cx+gx*FL/gz,YH+FL/gz)*(1-.35*q/6));}}
        v*=1-.9*sh;
        const shade=orb?.12+.88*sst(.35,1.7,d):1-.5*sst(2.1,3.8,d);
        const E=s.h/(r2*r)*shade*v;df+=E/3;
        const hx=dx/r-x*vl,hy=s.h/r+vy,hz=dz/r-z*vl,s2=(hx*hx+hz*hz)/(hy*hy),vh=(hx*-x*vl+hy*vy+hz*-z*vl)/Math.hypot(hx,hy,hz),F=.04+.96*Math.pow(1-vh,5);
        sp+=(.62*lobe(s2,.13)+.38*lobe(s2,.27))*F/(4*Math.max(vy,.12))*shade*v/r2/3;}
        return [df,sp];};
      let q=one(SL,false);o.ld[k]=q[0];o.ls[k]=q[1];q=one(SO,true);o.od[k]=q[0];o.os[k]=q[1];
      const a=1-.62*at(near,X,Y-3)-.3*at(far,X,Y-6),d2=(x-ROOM.x)**2+(z-ROOM.z)**2;
      o.ao[k]=Math.max(.06,a);o.room[k]=ROOM.I*ROOM.h/Math.pow(ROOM.h*ROOM.h+d2,1.5)+ROOM.flat;
    }}
  return o;
}
function makeScene(){
  const rows0=PH-T0-DY,c=mk(Wb,PH),x=c.getContext("2d",{willReadFrequently:true});x.fillStyle="#000";x.fillRect(0,0,Wb,PH);
  const mid=Math.round(Wb/2);
  x.save();x.beginPath();x.rect(0,0,mid,PH);x.clip();x.drawImage(dial.clean,Lx,DY);x.restore();
  x.save();x.beginPath();x.rect(mid,0,Wb-mid,PH);x.clip();x.drawImage(dial.clean,Rx,DY);x.restore();
  const im=x.getImageData(0,0,Wb,PH),o=im.data,T=new Float32Array(Wb*TR).fill(1),A=new Float32Array(Wb*TR),{P,A:OA,hue,bin}=wood;
  for(let y=0;y<TR;y++)for(let X=0;X<Wb;X++){const p=X<mid?X-Lx:X-Rx;if(p<0||p>=PW)continue;T[y*Wb+X]=P[y*PW+p];A[y*Wb+X]=OA[y*PW+p];}
  // the two halves of the table meet behind the stand; blended, because some menus have no stand
  for(let y=0;y<TR;y++)for(let X=mid-24;X<mid+24;X++){const f=(X-mid+24.5)/48;T[y*Wb+X]=P[y*PW+X-Lx]*(1-f)+P[y*PW+X-Rx]*f;}
  if(Lx>0)grow(T,Wb,Lx,0,-1,15,11);
  if(Rx+PW<Wb)grow(T,Wb,Rx+PW,Wb,1,18,23);
  const E=lightTable(),lampT=mk(Wb,PH),orbT=mk(Wb,PH),lx=lampT.getContext("2d"),bx=orbT.getContext("2d"),li=lx.createImageData(Wb,PH),bi=bx.createImageData(Wb,PH);
  // every board has its own tone and darker and lighter lengths, as sawn wood has
  const Wt=(Wb>>3)+1,tone=new Float32Array(Wt*rows0);
  for(let y=0;y<rows0;y++){let b=0;while(b+1<BANDS.length&&y>=BANDS[b+1])b++;const z=FL/(y+T0+DY-YH);
    for(let i=0;i<Wt;i++){const wxp=(i*8-Wb/2)*z/FL;tone[y*Wt+i]=Math.exp(.95*(noise(wxp*1.5+b*17.3+40,b*5.1+z*.9)-.5)+.35*(noise(wxp*5+b*9.7,z*9+b*3)-.5)+.10*((b*37%7)/3-1));}}
  const {lamp:La,orb:Oa}=LIGHTS,kd=EXPO/Math.PI,rows=PH-T0-DY,w=E.w;
  for(let y=0;y<rows;y++){const j=y>>1,fy=(y&1)/2;
    for(let X=0;X<Wb;X++){const i=X>>1,fx=(X&1)/2,a=j*w+i,w0=(1-fx)*(1-fy),w1=fx*(1-fy),w2=(1-fx)*fy,w3=fx*fy,g=m=>m[a]*w0+m[a+1]*w1+m[a+w]*w2+m[a+w+1]*w3;
      const t0=T[y*Wb+X],t=(t0<1?t0:1+(t0-1)*.6)*tone[y*Wt+(X>>3)],q=bin(t0),b=q|0,f=q-b,ts=Math.min(3.2,Math.pow(t,1.25)),ao=g(E.ao),ld=g(E.ld)*La.I*ao**.5,ls=g(E.ls)*La.I*La.gloss,od=g(E.od)*Oa.I*ao**.5,os=g(E.os)*Oa.I*Oa.gloss,rm=g(E.room)*ao;
      const k=((y+T0+DY)*Wb+X)*4,al=A[y*Wb+X];
      for(let c=0;c<3;c++){
        const alb=ALB[c]*(hue[b*3+c]*(1-f)+hue[b*3+3+c]*f)/wood.h0[c]*t;
        const l=alb*ld*kd*La.hue[c]+ls*ts*EXPO*La.shine[c],r=alb*od*kd*Oa.hue[c]+os*ts*EXPO*Oa.shine[c],m=alb*rm*kd*ROOM.hue[c];
        const v=enc(l+r+m);o[k+c]=al>0?enc(LIN[v]*(1-al)+LIN[o[k+c]]*al):v;
        li.data[k+c]=enc(l);bi.data[k+c]=enc(r);
      }
      o[k+3]=255;li.data[k+3]=bi.data[k+3]=255*(1-al);
    }}
  // the glow of the lamp in the air is the same on every side of it
  if(Lx>0){const cxL=Lx+223,cyL=320+DY,R=Math.ceil(Math.hypot(cxL,cyL))+4,pr=new Float32Array(R*3),pn=new Float32Array(R);
    for(let y=0;y<200;y++)for(let p=260;p<620;p++){const r=Math.hypot(p-223,y-320)|0;if(r<R){pn[r]++;for(let q=0;q<3;q++)pr[r*3+q]+=LIN[px.data[(y*PW+p)*4+q]];}}
    let last=0;for(let r=0;r<R;r++){if(pn[r]>3){for(let q=0;q<3;q++)pr[r*3+q]/=pn[r];last=r;}else for(let q=0;q<3;q++)pr[r*3+q]=last?pr[last*3+q]*Math.exp((last-r)/40):0;}
    const pf=gaussRows(pr,3,R,9);
    for(let y=0;y<T0+DY;y++){const e=[0,1,2].map(q=>{let s=0;if(y>=DY)for(let j=0;j<6;j++)s+=LIN[px.data[((y-DY)*PW+j)*4+q]]/6;const r=Math.hypot(223,y-cyL)|0;return s-pf[Math.min(R-1,r)*3+q];});
      for(let X=0;X<Lx+30;X++){const k=(y*Wb+X)*4,r=Math.min(R-1,Math.hypot(X-cxL,y-cyL)|0),f=X<Lx?1:1-(X-Lx)/30,n=((X*7919+y*104729)%97)/97-.5;
        for(let q=0;q<3;q++){const v=Math.max(0,pf[r*3+q]+e[q]*Math.exp(Math.min(0,X-Lx)/60));o[k+q]=clamp(enc(v)*f+o[k+q]*(1-f)+n*.9,0,255);}}}}
  const out3=mk(Wb,PH);out3.getContext("2d").putImageData(im,0,0);lx.putImageData(li,0,0);bx.putImageData(bi,0,0);
  return {c:out3,lampT,orbT};
}

/* ---------- the watch: a clean dial under the painted rim, in the painted light ---------- */
const W0={x:307.7,y:807.4,a:73.6,b:20.6,rot:-.036,k:.045,xii:17*Math.PI/180};
const WA=W0.a*Math.sqrt(1-W0.k*W0.k),WB=W0.b*(1-W0.k*W0.k),WY=-W0.b*W0.k; // circle seen in perspective
function onDial(ang,r,lift=0){   // a point of the dial (clock angle, radius) on the picture
  const t=ang+W0.xii,u=Math.sin(t)*r,v=Math.cos(t)*r,w=1+W0.k*v,X=WA*u/w,Y=WY-WB*v/w-lift,c=Math.cos(W0.rot),s=Math.sin(W0.rot);
  return [W0.x+X*c-Y*s,W0.y+X*s+Y*c];
}
function makeDial(){
  const Z=4,w=168,h=60,x0=224,y0=777,d=px.data;
  const inside=(x,y)=>{const c=Math.cos(W0.rot),s=Math.sin(W0.rot),X=(x-W0.x)*c+(y-W0.y)*s,Y=-(x-W0.x)*s+(y-W0.y)*c;return [X,Y,Math.hypot(X/W0.a,Y/W0.b)];};
  // light on the enamel: take the painted dial, close the ink lines, blur
  let L=[0,1,2].map(q=>{const a=new Float32Array(w*h);for(let y=0;y<h;y++)for(let x=0;x<w;x++)a[y*w+x]=inside(x+x0+.5,y+y0+.5)[2]<.93?LIN[d[((y+y0)*PW+x+x0)*4+q]]:0;return a;});
  const M=Float32Array.from({length:w*h},(_,i)=>inside(i%w+x0+.5,(i/w|0)+y0+.5)[2]<.93?1:0);
  const morph=(a,rx,ry,mx)=>{const o=new Float32Array(a.length);for(let y=0;y<h;y++)for(let x=0;x<w;x++){if(!M[y*w+x])continue;let v=mx?0:9;
    for(let j=-ry;j<=ry;j++)for(let i=-rx;i<=rx;i++){const X=x+i,Y=y+j;if(X<0||Y<0||X>=w||Y>=h||!M[Y*w+X]||(i*i)/(rx*rx)+(j*j)/(ry*ry)>1.01)continue;const q=a[Y*w+X];v=mx?Math.max(v,q):Math.min(v,q);}o[y*w+x]=v;}return o;};
  const n=gaussCols(gaussRows(M,w,h,2.2),w,h,6);
  L=L.map(a=>{const b=gaussCols(gaussRows(morph(morph(a,6,3,true),6,3,false),w,h,2.2),w,h,6);return b.map((v,i)=>v/Math.max(n[i],1e-3));});
  // the drawing on the enamel, flat, already squeezed to the height it is seen at
  const A=mk(2*WA*Z,2*W0.b*Z),t=A.getContext("2d");
  t.fillStyle="#fff";t.fillRect(0,0,A.width,A.height);t.filter="blur(.9px)";
  t.setTransform(WA*Z,0,0,A.height/2,A.width/2,A.height/2);t.rotate(W0.xii);
  const ring=(r,l,c)=>{t.strokeStyle=c;t.lineWidth=l;t.beginPath();t.arc(0,0,r,0,7);t.stroke();};
  ring(.955,.012,"#6d5c50");ring(.885,.010,"#6d5c50");ring(.5,.010,"#a99683");
  for(let i=0;i<60;i++){t.save();t.rotate(i*Math.PI/30);t.fillStyle="#2a2019";const f=i%5?.009:.02;t.fillRect(-f,-.955,2*f,.07);t.restore();}
  t.fillStyle="#17110e";t.textAlign="center";t.textBaseline="middle";t.font="700 .3px Georgia";
  const flat=(txt,i)=>{t.save();t.rotate(i*Math.PI/6);t.translate(0,-.7);t.scale(.0088*(txt.length>3?.62:txt.length>2?.7:.82),.0100);t.font="700 27px Georgia";t.fillText(txt,0,0);t.restore();};
  ["XII","I","II","III","IIII","V","","VII","VIII","IX","X","XI"].forEach((s,i)=>s&&flat(s,i));
  t.save();t.translate(0,.56);t.fillStyle="#f3ece4";t.beginPath();t.arc(0,0,.3,0,7);t.fill();ring(.3,.014,"#5c4a3d");
  for(let i=0;i<12;i++){t.save();t.rotate(i*Math.PI/6);t.fillStyle="#2a2019";t.fillRect(-.012,-.29,.024,.08);t.restore();}t.restore();
  const ad=t.getImageData(0,0,A.width,A.height).data;
  // put it on the picture: perspective, painted light, thin shadow of the rim
  const O=mk(w*Z,h*Z),ot=O.getContext("2d"),im=ot.createImageData(w*Z,h*Z);
  const samp=(a,X,Y)=>{X=clamp(X,0,w-1.01);Y=clamp(Y,0,h-1.01);const i=X|0,j=Y|0,f=X-i,e=Y-j,k=j*w+i;return (a[k]*(1-f)+a[k+1]*f)*(1-e)+(a[k+w]*(1-f)+a[k+w+1]*f)*e;};
  for(let j=0;j<h*Z;j++)for(let i=0;i<w*Z;i++){
    const X=x0+(i+.5)/Z,Y=y0+(j+.5)/Z,[u0,v0,r]=inside(X,Y);if(r>1.03)continue;
    const yy=v0-WY,v=-yy/(WB+W0.k*yy),u=u0*(1+W0.k*v)/WA,ai=(clamp(Math.round((v*-.5+.5)*A.height),0,A.height-1)*A.width+clamp(Math.round((u*.5+.5)*A.width),0,A.width-1))*4;
    const edge=(1-r)*W0.b,k=(j*w*Z+i)*4,up=clamp(-v0/W0.b*.75-u0/W0.a*.35+.35,0,1),ao=1-(.62*up+.12)*Math.exp(-Math.max(0,edge)/1.5);
    for(let q=0;q<3;q++)im.data[k+q]=enc(samp(L[q],X-x0-.5,Y-y0-.5)*LIN[ad[ai+q]]*ao);
    im.data[k+3]=255*sst(-.25,.75,edge);
  }
  ot.putImageData(im,0,0);
  const clean=mk(PW,PH),cx=clean.getContext("2d");cx.drawImage(bg,0,0);
  // the window of the case is emptied where wheels turn; the painted depth stays where none passes
  {const e=mk(PW,PH),t=e.getContext("2d");t.fillStyle="#fff";t.filter="blur(1.2px)";for(const k in WH){const q=WH[k];t.beginPath();t.arc(q.x,q.y,q.m*q.N/2+q.m+1.2,0,7);t.fill();}
   t.filter="none";t.globalCompositeOperation="source-in";const f=t.createRadialGradient(385,545,8,395,560,80);f.addColorStop(0,"#0d0805");f.addColorStop(1,"#040302");t.fillStyle=f;t.fillRect(320,490,150,150);
   cx.save();opening(cx);cx.clip();cx.drawImage(e,0,0);cx.restore();}
  const full=mk(PW,PH),fx=full.getContext("2d");fx.drawImage(clean,0,0);fx.imageSmoothingQuality="high";fx.drawImage(O,x0,y0,w,h);
  return {clean:full,O,x0,y0,w,h};
}

/* ---------- the clockwork: four wheels, one train ---------- */
function opening(c){             // the window in the case, everything in front of it stays painted
  c.beginPath();[[338.6,509.5],[360.3,509.5],[361.2,514.2],[436.5,511],[439,506.6],[455,506.6],[455.4,621.3],[440.4,622.8],[439.6,613.8],[425,615.4],[399.3,618.8],[368,622.4],[362,627.5],[353,632],[348.2,632.3],[342.6,621],[338.8,619.5]].forEach((p,i)=>i?c.lineTo(...p):c.moveTo(...p));c.closePath();
}
// N teeth, m tooth size; two wheels mesh only if m is the same and the distance is m(N1+N2)/2
const MF=68.05*2/52,MB=53.9*2/51;
const WH={
  small:{N:20,m:MF,x:372.5,y:534.5,kind:"dome"},
  big:{N:32,m:MF,x:377,y:602.4,kind:"disc"},
  ring:{N:38,m:MB,x:400.7,y:554.1,kind:"spokes"},
  side:{N:40,m:MB,x:482.5,y:550.2,kind:"spokes"}};
const PINION=13;                 // sits behind the big wheel on its axle and is driven by the ring wheel
{const s=WH.small,b=WH.big,d=Math.hypot(b.x-s.x,b.y-s.y),k=MF*52/2/d;s.x=b.x+(s.x-b.x)*k;s.y=b.y+(s.y-b.y)*k;
 const r=WH.ring,p=WH.side,e=Math.hypot(p.x-r.x,p.y-r.y),q=MB*78/2/e;p.x=r.x+(p.x-r.x)*q;p.y=r.y+(p.y-r.y)*q;}
const TW=Math.PI*2;
const meshed=(a,b,ta)=>{const f=Math.atan2(b.y-a.y,b.x-a.x);return f+Math.PI-Math.PI/b.N+a.N/b.N*(f-ta);};
function angles(t){              // the ring wheel drives; one turn of the smallest wheel takes 90 s
  const r=t*TW/(90*(38/PINION)*(32/20));
  const big=-r*38/PINION+.31;
  return {ring:r,side:meshed(WH.ring,WH.side,r),big,small:meshed(WH.big,WH.small,big)};
}
const noise=(()=>{const R=rnd(5),p=Float32Array.from({length:4096},()=>R());const v=(x,y)=>{const i=Math.floor(x),j=Math.floor(y),f=x-i,e=y-j,a=f*f*(3-2*f),b=e*e*(3-2*e),q=(i,j)=>p[((i&63)+(j&63)*64)];
  return (q(i,j)*(1-a)+q(i+1,j)*a)*(1-b)+(q(i,j+1)*(1-a)+q(i+1,j+1)*a)*b;};return (x,y)=>.55*v(x,y)+.3*v(x*2.1+7,y*2.1+3)+.15*v(x*4.3+1,y*4.3+9);})();
const Q=5;                       // points of the wheel drawing per picture pixel
function makeWheel(w){
  const rp=w.m*w.N/2,tip=rp+w.m*.92,root=rp-w.m*1.1,R=Math.ceil(tip+2),n=2*R*Q,H=new Float32Array(n*n),tx=new Float32Array(n*n*7);
  const rim=w.kind==="spokes"?root-5.2:0,hub=w.kind==="spokes"?6.5:0;
  for(let j=0;j<n;j++)for(let i=0;i<n;i++){
    const x=(i+.5)/Q-R,y=(j+.5)/Q-R,r=Math.hypot(x,y),a=Math.atan2(y,x);
    let p=a*w.N/TW;p=Math.abs(p-Math.round(p));
    const half=.226+(rp-r)/w.m*.095;                         // a tooth is wider at the root
    const side=(half-p)*TW*r/w.N,out=Math.min(tip-r,side);
    let d=Math.max(root-r,out);if(root-r<0&&out<0)d=out;
    let base=[.30,.185,.085],rough=.5,h=0;
    if(w.kind==="spokes"){
      let hole=r-rim;let sp=1e9;for(let s=0;s<5;s++){const b=s*TW/5,c=Math.cos(b),q=Math.sin(b),al=x*c+y*q;if(al>0)sp=Math.min(sp,Math.abs(-x*q+y*c)-1.25-.02*r);}
      d=Math.min(d,Math.max(hole,-sp,hub-r));
      h=1.1*sst(0,1.1,d);base=[.25,.15,.065];
      if(r>rim-.3&&r<root)h+=.35*sst(rim,rim+1,r)*sst(root+.4,root-1,r);
    }else if(w.kind==="disc"){
      h=1.3*sst(0,1.1,d);
      const disc=29.6,gap=33.2;                     // engraved disc, dark groove, toothed rim
      if(r<gap+.8)h-=1.8*sst(gap+.8,gap,r)*(1-sst(disc+.6,disc,r));
      if(r<disc){const q=noise(x*.19+20,y*.19+20)+.5*noise(x*.41+3,y*.41+31);h+=.13*Math.sin(q*26)*sst(disc,disc-2,r)*sst(7.5,9.5,r);base=[.36,.25,.14];}
      else if(r<gap)base=[.02,.014,.008];
    }else{
      h=1.3*sst(0,1.1,d);const cap=root-2.3;
      if(r<cap){h+=1.1*Math.sqrt(Math.max(0,1-(r/cap)**2))+.5*sst(cap,cap-1.2,r);base=[.10,.105,.115];rough=.32;}
    }
    const ns=noise(x*.32+40+w.N,y*.32+11),fine=noise(x*1.5+w.N,y*1.5);
    h+=.10*fine;const wear=.25+1.15*Math.pow(ns,1.4)*1.3,k=(j*n+i)*7;H[j*n+i]=h;
    tx[k]=clamp(d*Q*.5+.5,0,1);tx[k+3]=base[0]*wear;tx[k+4]=base[1]*wear*(.94+.12*fine);tx[k+5]=base[2]*wear*(.85+.3*fine);tx[k+6]=rough;
  }
  for(let j=1;j<n-1;j++)for(let i=1;i<n-1;i++){const k=(j*n+i)*7;tx[k+1]=-(H[j*n+i+1]-H[j*n+i-1])*Q/2;tx[k+2]=-(H[j*n+n+i]-H[j*n-n+i])*Q/2;}
  return Object.assign(w,{R,n,tx});
}
// one fixed light for the whole case, the same as on the painted screws: from above, a little from the left
const KL=(()=>{const v=[-.36,-.74,.57],l=Math.hypot(...v);return v.map(c=>c/l)})(),KHv=(()=>{const v=[KL[0],KL[1],KL[2]+1],l=Math.hypot(...v);return v.map(c=>c/l)})();
function lit(nx,ny,r,gc,b,rough,shade,out){
  const l=1/Math.sqrt(nx*nx+ny*ny+1);nx*=l;ny*=l;const nz=l;
  const nl=Math.max(0,nx*KL[0]+ny*KL[1]+nz*KL[2]),nh=Math.max(0,nx*KHv[0]+ny*KHv[1]+nz*KHv[2]);
  const sp=Math.pow(nh,rough<.4?46:20)*(rough<.4?2.6:1.5)*shade,sky=.05+.85*sst(-.05,.95,-ny*.85-nx*.35);
  const df=.42*nl*shade+sky*.6*(.4+.6*shade);
  out[0]=r*(df+sp)*.98;out[1]=gc*(df+sp)*.66;out[2]=b*(df+sp)*.44;   // warm light
}
// what the painter put there: palettes of the painted parts, the lit disc, the still middle parts
let PAL,disc;
const zone=(k,r)=>k==="big"?(r<33.4?0:1):k==="small"?2:3;
function palettes(){
  const d=px.data,at=(x,y)=>{const i=((y|0)*PW+(x|0))*4;return [LIN[d[i]],LIN[d[i+1]],LIN[d[i+2]]];},Yl=c=>.2126*c[0]+.7152*c[1]+.0722*c[2];
  const take=(cx,cy,r0,r1,a0,a1,min)=>{const v=[];for(let y=Math.floor(cy-r1);y<=cy+r1;y++)for(let x=Math.floor(cx-r1);x<=cx+r1;x++){const r=Math.hypot(x+.5-cx,y+.5-cy);let a=Math.atan2(y+.5-cy,x+.5-cx)*180/Math.PI;if(a<a0)a+=360;if(r<r0||r>r1||a>a1)continue;const c=at(x,y);if(Yl(c)>min)v.push(c);}return v.sort((p,q)=>Yl(p)-Yl(q));};
  const src=[take(377,602.4,11,29,180,360,0),take(377,602.4,33.5,43,195,345,.004),take(372.5,534.5,20.5,27.5,95,265,.004),take(400.7,554.1,33,42,-65,75,.004)];
  PAL=src.map(v=>{const o=[];for(let i=0;i<33;i++){const m=i/32*(v.length-1),w=Math.max(2,v.length*.02),a=Math.max(0,Math.floor(m-w)),b=Math.min(v.length,Math.ceil(m+w)+1),s=[0,0,0];for(let j=a;j<b;j++)for(let q=0;q<3;q++)s[q]+=v[j][q]/(b-a);o.push(s);}return o;});
  // the engraved disc: its light stays, its engraving turns
  const n=64,x0=345,y0=570,Y=[0,1,2].map(()=>new Float32Array(n*n)),W=new Float32Array(n*n),Ym=new Float32Array(n*n);
  for(let j=0;j<n;j++)for(let i=0;i<n;i++){const X=x0+i+.5,Z=y0+j+.5,r=Math.hypot(X-377,Z-602.4);if(r<29.4&&r>9.5&&Z<616-(X-377)*.06){const c=at(X,Z);W[j*n+i]=1;for(let q=0;q<3;q++)Y[q][j*n+i]=c[q];Ym[j*n+i]=Yl(c);}}
  const bl=(a,s)=>gaussCols(gaussRows(a,n,n,s),n,n,s),wb=bl(W,5),lf=Y.map(a=>{const b=bl(a,5);return b.map((v,i)=>v/Math.max(wb[i],1e-3));}),lm=bl(Ym,5).map((v,i)=>v/Math.max(wb[i],1e-3));
  const dt=new Float32Array(n*n);for(let i=0;i<n*n;i++)dt[i]=W[i]?clamp(Ym[i]/lm[i],.25,2.6):0;
  // the part under the case cannot be seen in the picture: the opposite half stands in for it
  for(let j=0;j<n;j++)for(let i=0;i<n;i++)if(!W[j*n+i]){const X=2*377-(x0+i+.5),Z=2*602.4-(y0+j+.5),a=Math.round(X-x0-.5),b=Math.round(Z-y0-.5);dt[j*n+i]=a>=0&&b>=0&&a<n&&b<n&&W[b*n+a]?clamp(Ym[b*n+a]/lm[b*n+a],.25,2.6):1;}
  const sm=(a,X,Z)=>{X=clamp(X-x0-.5,0,n-1.01);Z=clamp(Z-y0-.5,0,n-1.01);const i=X|0,j=Z|0,f=X-i,e=Z-j,k=j*n+i;return (a[k]*(1-f)+a[k+1]*f)*(1-e)+(a[k+n]*(1-f)+a[k+n+1]*f)*e;};
  disc={light:(X,Z,q)=>sm(lf[q],X,Z),mark:(X,Z)=>sm(dt,X,Z)};
}
let LUT;                         // brightness of a drawn point → painted colour of the same rank
function learn(){
  const h=[0,1,2,3].map(()=>[]);LUT=null;
  for(const t of [0,3.1]){const a=angles(t);tally=h;plane(gFront,["big","small"],a,null);plane(gBack,["side","ring"],a,["big","small"].map(k=>[k,Math.cos(a[k]),Math.sin(a[k])]));tally=null;}
  LUT=h.map((v,z)=>{v.sort((a,b)=>a-b);const o=new Float32Array(257*3),P=PAL[z];let j=0;for(let i=0;i<=256;i++){while(j<v.length&&v[j]<i)j++;const u=(j/Math.max(1,v.length))*32,b=Math.min(31,u|0),f=u-b;for(let q=0;q<3;q++)o[i*3+q]=P[b][q]*(1-f)+P[b+1][q]*f;}
    const s=gaussRows(o,3,257,5);return s;});
}
let tally=null;
const GB={x:334,y:503,w:126,h:134,Z:2};
let gBack,gFront,gCv,hubs,winMask;
function wheelsInit(){
  for(const k in WH)makeWheel(WH[k]);
  const w=GB.w*GB.Z,h=GB.h*GB.Z;gBack=mk(w,h);gFront=mk(w,h);gCv=mk(w,h);
  {const c=mk(w,h),t=c.getContext("2d");t.setTransform(GB.Z,0,0,GB.Z,-GB.x*GB.Z,-GB.y*GB.Z);opening(t);t.lineWidth=2;t.fill();t.stroke();const m=t.getImageData(0,0,w,h).data;winMask=Uint8Array.from({length:w*h},(_,i)=>m[i*4+3]>0?1:0);}
  for(const c of [gBack,gFront]){c.t=c.getContext("2d");c.im=c.t.createImageData(w,h);}
  // round smooth parts look the same at any angle: they stay the painted ones
  const spot=(cx,cy,r,soft)=>{const Z=4,n=Math.ceil(r+2)*2,c=mk(n*Z,n*Z),t=c.getContext("2d");t.imageSmoothingQuality="high";t.setTransform(Z,0,0,Z,(n/2-cx)*Z,(n/2-cy)*Z);
    t.filter="blur("+soft*Z+"px)";t.beginPath();t.arc(cx,cy,r,0,7);t.fill();t.filter="none";t.globalCompositeOperation="source-in";t.drawImage(bg,0,0);return {c,x:cx-n/2,y:cy-n/2,s:n};};
  hubs={small:spot(372.4,534.3,20.4,.35),big:spot(378.3,602.6,9.8,.4),ring:spot(401.3,554.3,9.4,.3)};
  palettes();learn();
}
const smp=new Float32Array(7);
function sample(w,c,s,X,Y,full){ // picture point → turned wheel drawing
  const dx=X-w.x,dy=Y-w.y,u=(dx*c+dy*s+w.R)*Q-.5,v=(-dx*s+dy*c+w.R)*Q-.5;
  if(u<1||v<1||u>=w.n-2||v>=w.n-2)return 0;
  const i=u|0,j=v|0,f=u-i,e=v-j,a=(1-f)*(1-e),b=f*(1-e),d=(1-f)*e,q=f*e,k=(j*w.n+i)*7,z=w.n*7,t=w.tx;
  const al=t[k]*a+t[k+7]*b+t[k+z]*d+t[k+z+7]*q;
  if(full&&al>.004)for(let m=1;m<7;m++)smp[m]=t[k+m]*a+t[k+7+m]*b+t[k+z+m]*d+t[k+z+7+m]*q;
  return al;
}
const out=[0,0,0];
function plane(cvs,list,ang,over){
  const {x,y,w,h,Z}=GB,d=cvs.im.data,W=w*Z,hid=over&&gFront.im.data;d.fill(0);
  for(const key of list){const q=WH[key],c=Math.cos(ang[key]),s=Math.sin(ang[key]);
    const i0=Math.max(0,Math.floor((q.x-q.R-x)*Z)),i1=Math.min(W,Math.ceil((q.x+q.R-x)*Z)),j0=Math.max(0,Math.floor((q.y-q.R-y)*Z)),j1=Math.min(h*Z,Math.ceil((q.y+q.R-y)*Z));
    for(let j=j0;j<j1;j++)for(let i=i0;i<i1;i++){
      if(!winMask[j*W+i]||hid&&hid[(j*W+i)*4+3]>251)continue;
      const X=x+(i+.5)/Z,Y=y+(j+.5)/Z,al=sample(q,c,s,X,Y,true);if(al<=.004)continue;
      const nx=smp[1]*c-smp[2]*s,ny=smp[1]*s+smp[2]*c;     // the relief turns, the light does not
      let sd=1;if(over)for(const o of over){const p=WH[o[0]];sd-=.4*sample(p,o[1],o[2],X-1.6,Y-3.2)+.28*sample(p,o[1],o[2],X-2.6,Y-5);}
      const deep=1;
      lit(nx,ny,smp[3],smp[4],smp[5],smp[6],Math.max(.06,sd),out);
      // metal turned on a lathe: two bright fans that stay in place while the wheel turns
      const rx=X-q.x,ry=Y-q.y,rr=Math.hypot(rx,ry)||1,fan=Math.pow((rx*KL[0]+ry*KL[1])/rr/.823,2);
      const k=(j*W+i)*4,f=deep*(.42+1.05*fan*fan)*(1.22-.0042*(X-337)-.0030*(Y-507));
      d[k+3]=255*al;
      if(key==="big"&&rr<30.2){                            // the painted disc itself
        const m=disc.mark(q.x+rx*c+ry*s,q.y-rx*s+ry*c),e=1-.75*sst(28.6,30.2,rr);for(let u=0;u<3;u++)d[k+u]=enc(disc.light(X,Y,u)*m*e);continue;}
      if(key==="big"&&rr<33.4){const e=.0016+.02*sst(32.6,33.4,rr);d[k]=enc(e*1.6);d[k+1]=enc(e);d[k+2]=enc(e*.6);continue;}
      const br=ENC[clamp((.2126*out[0]+.7152*out[1]+.0722*out[2])*f*4096,0,4096)|0],zn=zone(key,rr);
      if(tally){if(al>.9&&(i+j)%2===0)tally[zn].push(br);continue;}
      const T=LUT[zn],b=br*3,dk=over?clamp(.25+.75*sd,.2,1):1;d[k]=enc(T[b]*dk);d[k+1]=enc(T[b+1]*dk);d[k+2]=enc(T[b+2]*dk);
    }}
  cvs.t.putImageData(cvs.im,0,0);
}
function wheels(t){
  const a=angles(t),{x,y,w,h,Z}=GB,c=gCv.getContext("2d"),ov=["big","small"].map(k=>[k,Math.cos(a[k]),Math.sin(a[k])]);
  plane(gFront,["big","small"],a,null);plane(gBack,["side","ring"],a,ov);
  c.setTransform(1,0,0,1,0,0);c.globalCompositeOperation="source-over";c.clearRect(0,0,w*Z,h*Z);c.imageSmoothingQuality="high";
  const kn=k=>{const q=hubs[k];c.drawImage(q.c,(q.x-x)*Z,(q.y-y)*Z,q.s*Z,q.s*Z);};
  c.drawImage(gBack,0,0);kn("ring");c.drawImage(gFront,0,0);kn("big");kn("small");
  // the wheels sit deep in the case: its edges keep the light off them
  c.setTransform(Z,0,0,Z,-x*Z,-y*Z);c.globalCompositeOperation="source-atop";c.filter="blur("+2.6*Z+"px)";c.strokeStyle="rgba(0,0,0,.85)";c.lineWidth=7;c.save();c.translate(1,2.2);opening(c);c.stroke();c.restore();c.filter="none";c.setTransform(1,0,0,1,0,0);
  c.globalCompositeOperation="destination-in";c.setTransform(Z,0,0,Z,-x*Z,-y*Z);c.filter="blur(.7px)";opening(c);c.fillStyle="#000";c.fill();c.filter="none";
}

/* ---------- the hands of the watch ---------- */
function hands(d){
  const m=d.getMinutes()+d.getSeconds()/60,h=d.getHours()%12+m/60;
  const sec=d.getSeconds()+Math.floor(d.getMilliseconds()/200)/5;   // five small beats a second, like a real lever watch
  const path=(ang,pts,lift,dx=0,dy=0)=>{g.beginPath();pts.forEach(([s,r],i)=>{const a=Math.atan2(s,r),q=Math.hypot(s,r),[x,y]=onDial(ang+a,q,lift);i?g.lineTo(x+dx,y+dy):g.moveTo(x+dx,y+dy);});g.closePath();};
  const spade=(L,w)=>[[-w*.7,-.13],[-w,0],[-w*.62,L*.62],[-w*2.1,L*.72],[-w*1.5,L*.8],[0,L],[w*1.5,L*.8],[w*2.1,L*.72],[w*.62,L*.62],[w,0],[w*.7,-.13]];
  const bat=(L,w)=>[[-w*.8,-.16],[-w,0],[-w*.75,L*.75],[0,L],[w*.75,L*.75],[w,0],[w*.8,-.16]];
  const set=[[h*Math.PI/6,spade(.5,.036),.7],[m*Math.PI/30,bat(.86,.03),1.1]];
  g.save();g.beginPath();g.ellipse(W0.x,W0.y,W0.a-.8,W0.b-.6,W0.rot,0,7);g.clip();
  // the small seconds dial
  const c=onDial(Math.PI,.56),s0=sec*Math.PI/30,tip=onDialAt(.56,s0,.25),tail=onDialAt(.56,s0+Math.PI,.09);
  g.strokeStyle="rgba(23,17,14,.9)";g.lineWidth=.75;g.lineCap="round";g.beginPath();g.moveTo(...tail);g.lineTo(...tip);g.stroke();
  g.fillStyle="#17110e";g.beginPath();g.ellipse(c[0],c[1],1.1,.6,0,0,7);g.fill();
  for(const [a,p,l] of set){g.fillStyle="rgba(40,18,8,.34)";path(a,p,0,l*1.1,l*.35);g.fill();}   // shadow falls away from the lamp
  for(const [a,p,l] of set){path(a,p,l);const f=g.createLinearGradient(W0.x-70,0,W0.x+70,0);f.addColorStop(0,"#3a2417");f.addColorStop(.5,"#181420");f.addColorStop(1,"#101019");g.fillStyle=f;g.fill();}
  const o=onDial(0,0,1.2),f=g.createRadialGradient(o[0]-1,o[1]-.8,.2,o[0],o[1],3.4);f.addColorStop(0,"#ffe2a0");f.addColorStop(.6,"#9a6a26");f.addColorStop(1,"#4a2d0c");
  g.fillStyle=f;g.beginPath();g.ellipse(o[0],o[1],3.2,1.5,W0.rot,0,7);g.fill();
  g.restore();
}
function onDialAt(off,ang,r){    // a point of the small dial, which sits at VI
  const x=Math.sin(ang)*r,y=Math.cos(ang)*r-off;return onDial(Math.atan2(x,y),Math.hypot(x,y),.4);
}
