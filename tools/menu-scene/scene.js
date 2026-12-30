/* The table of the main menu: its light, wood, watch and clockwork, calculated from
 * upstream's own menu-background.png, main-menu.png and single-player.png.
 *
 * Upstream's pictures give the things, their shapes and places, the grain of the wood and
 * the case of the clockwork. The light and the shadows on them are calculated from one
 * lamp on the left, one orb on the right and a dim room, and every surface shines as its
 * material does: old wood, tarnished brass, worn steel, bone, leather, glass. There is a
 * table without the board, and the shade of the board as a picture of its own. export.py
 * runs this in a headless browser and layers.js cuts the result into the files the engine
 * loads. Coordinates are pixels of the 1672x941 picture. */
const load=s=>new Promise(r=>{const i=new Image();i.onload=()=>r(i);i.src=s});
const mk=(w,h)=>{const c=document.createElement("canvas");c.width=Math.round(w);c.height=Math.round(h);return c};
const clamp=(v,a,b)=>v<a?a:v>b?b:v, sst=(a,b,v)=>{v=clamp((v-a)/(b-a),0,1);return v*v*(3-2*v)};
// all light is added and multiplied in linear light, not in screen values
const LIN=Float32Array.from({length:256},(_,i)=>Math.pow(i/255,2.2));
const ENC=Uint8ClampedArray.from({length:4097},(_,i)=>Math.round(255*Math.pow(i/4096,1/2.2)));
const enc=v=>v<.02?Math.round(255*Math.pow(v<0?0:v,1/2.2)):ENC[v>=1?4096:(v*4096)|0];      // in the dark the table is too coarse
const rnd=s=>()=>{s|=0;s=s+0x6D2B79F5|0;let t=Math.imul(s^s>>>15,1|s);t=t+Math.imul(t^t>>>7,61|t)^t;return((t^t>>>14)>>>0)/4294967296};

let bg,mm,plaque,Wb,ox,Lx,Rx,scene,px,wood,dial,g;
const PW=1672,PH=941,T0=576,TR=PH-T0;            // picture size, first row of the table, table rows
const shape=(x,p)=>{x.beginPath();p.forEach((q,i)=>i?x.lineTo(...q):x.moveTo(...q));x.closePath();};
const round=(x,p)=>{const m=i=>[0,1].map(k=>(p[i%p.length][k]+p[(i+1)%p.length][k])/2);x.beginPath();x.moveTo(...m(0));for(let i=1;i<=p.length;i++)x.quadraticCurveTo(...p[i%p.length],...m(i));x.closePath();};   // the same without corners

/* ---------- the best of upstream's three pictures ---------- */
// main-menu.png holds a sharper front half of the gun, a little larger and turned. It is only moved, turned and
// scaled onto the gun of menu-background.png: whatever is straight there, the barrel and the ramrod, stays straight.
// Only the end of the ramrod is painted two points too high behind its clamp; it goes back into the line.
const FRONT=(x,y)=>{y-=2.1*sst(532,535.5,x)*sst(568,564.5,x)*sst(755,760,y)*sst(776,771.5,y);return [1.0982*x+.0083*y-117.47,.0754*x+1.1406*y-110.06];};
const RING=[[409,689.5],[399.5,696.5],[388.5,708.5],[380,720.5],[375,731.5],[373.5,742.5],[373.5,751.5],[377,759.5],[385,765.5],[392,768],[392,800],[660,800],[660,680],[457,680],[456,688.5],[452,689.5],[440,688],[432,688],[426,690.5],[421,695],[416,691]];   // the front half starts at the brass ring
function bestPicture(){          // menu-background.png with that gun, and without the pale scraps in the glass of the orb
  const c=mk(PW,PH),x=c.getContext("2d",{willReadFrequently:true});x.drawImage(mm,0,0);const m=x.getImageData(0,0,PW,PH).data;x.drawImage(bg,0,0);
  const X=360,Y=680,w=280,h=112,p=mk(PW,PH),t=p.getContext("2d"),im=t.createImageData(w,h),old=x.getImageData(X,Y,w,h).data;
  const cubic=(a,b,c,d,f)=>b+.5*f*(c-a+f*(2*a-5*b+4*c-d+f*(3*(b-c)+d-a))),fit=[0,1,2].map(()=>[0,0]);
  for(let j=0;j<h;j++)for(let i=0;i<w;i++){const [u,v]=FRONT(X+i+.5,Y+j+.5),a=clamp(Math.floor(u-.5),1,PW-3),b=clamp(Math.floor(v-.5),1,PH-3),f=u-.5-a,e=v-.5-b,k=(j*w+i)*4;
    for(let q=0;q<3;q++){const r=n=>cubic(...[-1,0,1,2].map(o=>m[((b+n)*PW+a+o)*4+q]),f);im.data[k+q]=cubic(r(-1),r(0),r(1),r(2),e);
      if(i>65&&i<150&&j>22&&j<62){fit[q][0]+=LIN[old[k+q]];fit[q][1]+=LIN[im.data[k+q]];}}
    im.data[k+3]=255;}
  // its wood in the light of menu-background.png
  for(let k=0;k<im.data.length;k+=4)for(let q=0;q<3;q++)im.data[k+q]=enc(LIN[im.data[k+q]]*fit[q][0]/fit[q][1]);
  t.putImageData(im,X,Y);t.globalCompositeOperation="destination-in";t.filter="blur(.8px)";shape(t,RING);t.fill();
  const only=cut(["gun"],.8).getContext("2d");only.globalCompositeOperation="source-in";only.drawImage(p,0,0);x.drawImage(only.canvas,0,0);
  // the scraps: glass from around them
  const gx=1236,gy=280,n=64,G=x.getImageData(gx,gy,n,n),s=mk(n,n),y=s.getContext("2d",{willReadFrequently:true});y.translate(-gx,-gy);shape(y,SCRAPS);y.lineWidth=2;y.fill();y.stroke();
  const out=y.getImageData(0,0,n,n).data,W=new Float32Array(n*n),d=G.data;for(let i=0;i<n*n;i++)W[i]=out[i*4+3]||d[i*4+2]<100||d[i*4]>40?0:1;
  const wb=gaussCols(gaussRows(W,n,n,6),n,n,6);
  for(let q=0;q<3;q++){const b=gaussCols(gaussRows(W.map((v,i)=>v*LIN[d[i*4+q]]),n,n,6),n,n,6);for(let i=0;i<n*n;i++){const k=out[i*4+3]/255;if(k)d[i*4+q]=enc(LIN[d[i*4+q]]*(1-k)+k*b[i]/wb[i]);}}
  x.putImageData(G,gx,gy);
  return c;
}
const SCRAPS=[[1249,322],[1251,307],[1258,300],[1266,306],[1273,312],[1275,322],[1275.5,336],[1262,337.6],[1251,338.4]];

/* ---------- the board on its stand, cut out of main-menu.png or single-player.png ---------- */
const BOARD=[[45.5,66],[47,59],[49,53],[51,47.5],[54,42],[58,35],[64,29],[69.5,24.5],[76,19.5],[82,16],[87,14],[150,13.6],[640,13.6],[643,15.5],[649,19.5],[654,23.5],[662,31.5],[668,39.5],[672.5,48],[675,56],[677.3,65],[677.5,757],
  [674,766.5],[669,778],[665,784],[660,790],[652,797.5],[643,803],[625,804.5],[98,804.5],[80,803],[71,797.5],[63,790],[58,784],[54,778],[49,766.5],[45.5,757]];
const STAND=[[24,850],[25,840],[28,828],[34,814],[43,804],[60,790],[80,778],[660,778],[680,790],[697,804],[706,813],[712,828],[716,846],[715,860],[710,870],[700,880],[684,893],[664,902],[634,911],[604,918],[554,925],[480,932],[420,935],[364,936],
  [300,934.5],[230,930],[184,921.5],[164,918],[144,914],[124,909],[104,903],[89,898],[74,894],[59,888],[46,881],[34,872],[27,862]];
function makePlaque(){
  const c=mk(720,941),x=c.getContext("2d",{willReadFrequently:true});
  x.filter="blur(.7px)";round(x,STAND);x.fill();shape(x,BOARD);x.fill();
  x.filter="none";x.globalCompositeOperation="source-in";x.drawImage(mm,476,0,720,941,0,0,720,941);
  // what upstream's gun hides is the right side turned over: the same wood, but in the light of the lamp, not of the orb
  const m=mk(720,941),y=m.getContext("2d",{willReadFrequently:true});
  for(const [axis,p,path] of [[740,STAND,round],[723,BOARD,shape]]){y.save();path(y,p);y.clip();y.translate(axis,0);y.scale(-1,1);y.drawImage(c,0,0);y.restore();}
  const own=x.getImageData(24,846,140,72).data,S=new Float32Array(3*64),n=new Float32Array(3*64),im=y.getImageData(0,700,160,180),d=im.data;
  for(let i=0;i<own.length;i+=4)if(own[i+3]===255){const b=(own[i]>>2)*3;for(let q=0;q<3;q++){S[b+q]+=own[i+q];n[b+q]++;}}
  const sum=gaussRows(S,3,64,3),count=gaussRows(n,3,64,3);
  for(let i=0;i<d.length;i+=4){const b=(d[i]>>2)*3;for(let q=1;q<3;q++)d[i+q]=d[i]*Math.min(1,sum[b+q]/sum[b]);}
  y.putImageData(im,0,700);
  y.globalCompositeOperation="destination-in";y.filter="blur(4px)";shape(y,[[-20,722],[46,732],[90,741],[113,752],[120,776],[126,800],[118,822],[92,838],[66,847],[-20,847]]);y.fill();
  x.globalCompositeOperation="source-atop";x.drawImage(m,0,0);
  x.globalCompositeOperation="source-over";lightBoard(x);
  // the stand presses on the table: a narrow dark line along its lower edge
  x.globalCompositeOperation="destination-over";x.filter="blur(1.6px)";x.globalAlpha=.9;x.translate(0,2);round(x,STAND);x.fill();x.resetTransform();
  return c;
}
// The board in the light of this table: the lamp on its left, the orb on its right. Upstream painted cold gleams on the
// lamp's side and none beside the orb. The title and the plaques inside the brass stay as the game draws them.
const NEAR={lamp:[-179,345,140],orb:[738,300,140]};      // where the lights are, in pixels of the board
function lightBoard(x){
  const w=720,h=PH,im=x.getImageData(0,0,w,h),d=im.data,v=new Float32Array(w*h);
  for(let i=0;i<w*h;i++)v[i]=.2126*LIN[d[i*4]]+.7152*LIN[d[i*4+1]]+.0722*LIN[d[i*4+2]];
  const b=gaussCols(gaussRows(v,w,h,5),w,h,5),wide=gaussCols(gaussRows(v.map((q,i)=>Math.max(0,q-1.35*b[i])),w,h,3),w,h,3),half=(t,m,r)=>clamp((t-m)/r,-.96,.96);
  for(let y=0;y<h;y++)for(let X=0;X<w;X++){const i=y*w+X,k=i*4;if(!d[k+3]||X>=143&&X<=577&&y>=108&&y<=721&&!((X<182||X>540)&&y<153))continue;
    const side=X<143?1:X>577?2:0,top=y<108,low=y>721&&y<746,rope=X>=116&&X<=608&&y>=83&&y<746,corner=rope&&(X<182||X>540)&&y<153,r=d[k],g=d[k+1],bl=d[k+2];
    // which way the surface looks: the brass is a half-round rope, the edge of the board is rounded, the stand is a disc
    let nx=0,ny=0,brass=rope?1:0;
    if(corner)brass=Math.max(sst(.52,.62,g/(r+1)),sst(.75,.9,bl/(r+1))*sst(30,60,g));
    else if(rope){if(side)nx=half(X,side===1?129.5:592.5,14);else ny=half(y,top?95:734,13);}
    else if(y>804)nx=half(X,370,360);
    else{if(X<80)nx=-half(80,X,36);else if(X>643)nx=half(X,643,36);if(y<50)ny=-half(50,y,38);else if(y>768)ny=half(y,768,38);}
    const nn=Math.max(1,Math.hypot(nx,ny)/.98);nx/=nn;ny/=nn;const nz=Math.sqrt(1-nx*nx-ny*ny);
    const from=([lx,ly,lz],near)=>{const a=lx-X,c=ly-y,q=a*a+c*c+lz*lz,m=Math.sqrt(q),e=Math.min(1.6,near*near/q),hx=a/m,hy=c/m,hz=lz/m+1,hm=Math.sqrt(hx*hx+hy*hy+hz*hz);
      return [e*Math.max(0,(nx*a+ny*c+nz*lz)/m*.85+.15),e*Math.pow(Math.max(0,(nx*hx+ny*hy+nz*hz)/hm),brass?26:10)];};
    const [ld,ls]=from(NEAR.lamp,330),[od,os]=from(NEAR.orb,215),fine=clamp(v[i]/(b[i]+.003),0,3),base=Math.min(v[i],1.35*b[i]),gleam=v[i]-base;
    const tar=clamp(sst(.42,.72,noise(X*.09+3,y*.09))*.8+.5*(noise(X*.4,y*.4)-.4),0,1)*sst(2,1.1,fine),kb=.62*(1-.4*tar),{sharp,soft}=STUFF.brass;
    for(let c=0;c<3;c++){const hue=STUFF.brass.hue[c]*(1-tar)+[1.50,.90,.38][c]*tar;
      const metal=kb*(hue*base*(.62*DIM[c]+1.25*ld*WARM[c]+.22*od*COLD[c])+hue*(sharp*gleam+soft*wide[i])*(.25*DIM[c]+2.0*ls*WARM[c])+(sharp*gleam+soft*wide[i])*1.0*os*COLD[c]+fine*(.060*ls*WARM[c]*hue+.022*os*COLD[c]));
      const wood=[2.42,.63,.25][c]*(base+.5*gleam)*(.78-.45*Math.max(0,nx)+.62*ld*(.5+.5*WARM[c])+.17*od*COLD[c])+fine*(.006*ls*WARM[c]+.004*os*COLD[c]);
      d[k+c]=enc(metal*brass+wood*(1-brass));}}
  x.putImageData(im,0,0);
}
function putFront(){             // the gun lies on the stand, the blade lies in front of it, as in the game of 2001
  const c=mk(720,PH),x=c.getContext("2d");x.drawImage(plaque,0,0);
  const px0=Wb/2-364,lay=(names,dx,soft,lift=0)=>{      // lift: the gun rests on the edge of the stand and rises from there, so does the distance to its shadow
    const m=cut(names,.8),t=m.getContext("2d");
    const s=mk(PW,PH),q=s.getContext("2d");q.fillStyle="#040201";q.drawImage(m,0,0);q.globalCompositeOperation="source-in";q.fillRect(0,0,PW,PH);
    t.globalCompositeOperation="source-in";t.drawImage(dial.clean,0,0);
    x.globalCompositeOperation="source-atop";
    for(const [ox,oy,b,a,k=1] of soft){x.filter="blur("+b+"px)";x.globalAlpha=a;x.setTransform(1,lift*k,0,1,ox,oy-42*lift*k);x.drawImage(s,dx-px0,DY);}
    x.resetTransform();x.filter="none";x.globalAlpha=1;x.drawImage(m,dx-px0,DY);};
  lay(["gun"],Lx,[[10,8,12,.6,1.5],[5,3,5,.6],[1,2,1.5,.75,.5]],.07);lay(["dagger"],Rx,[[-4,5,5,.5]]);
  return c;
}

/* ---------- outlines of the things on the table (coordinates of the picture) ---------- */
const OUT={
 lamp:[[205,560],[205,580],[206,592],[204,600],[198,607],[186,614],[170,620],[150,626],[139,630],[134,635],[138,641],[150,645],[175,647],[205,648],[235,647],[280,645],[280,619],[262,616],[248,610],[236,602],[231,592],[232,580],[233,560]],
 machine:[[281,540],[475,540],[475,626],[482,626],[489,634],[491,642],[488,652],[481,656],[475,655],[476,680],[474,689],[452,691],[271,691],[270,650],[270,625],[281,623]],
 gun:[[17,760],[18,752],[22,744],[32,739],[45,736],[60,730],[80,717],[100,710],[122,699],[140,692],[158,689],[166,683],[175,677],[190,676],[205,675],[222,669],[229,667],[230,661],[240,656],[255,651.5],[278,651],[285,649],[295,642],[305,636],[318,632],[330,627],[342,619],[346,621],[341,632],[340,637],[344,640],[352,647],[372,650],[390,653],[403,655],[412,654],[420,653.5],[428,657],[438,655.5],[447,657],[453,665],[455,675],[454,684],[457,688.5],[463,690.5],[480,692.3],[500,695.8],[520,699],[540,701.5],[562,704.8],[586,707.9],[605,709.5],[612,711],[620,711.7],[625,713.8],[629,717.3],[631.5,721.2],[632.7,731],[632.3,738],[629,751],[625,757.7],[620,763],[615,767],[609.5,768.5],[604,767.5],[600,764],[588.5,764.5],[587,768.5],[593.5,770],[590.5,776],[586,776],[584,779.6],[582,784],[579,787],[575,788],[571,787],[568,783.5],[566,777],[559,779],[555,776],[550.5,779],[548,783.5],[546.5,788],[542.5,791],[538.5,791.5],[534.5,789],[532.3,783.5],[533,778.5],[536,774.5],[528,772],[500,769],[475,765.5],[450,761],[422,755.5],[417,759],[410,761],[402,761.5],[392,763],[384,766],[375,771],[360,773],[340,771],[320,768],[300,763],[285,753],[279,747],[263,740],[258,743],[245,755],[228,765],[210,772],[192,773],[178,769],[170,761],[170,752],[160,755],[145,761],[130,769],[115,778],[100,787],[88,794],[78,798],[66,798],[55,796],[42,798],[30,792],[21,783],[16,772]],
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
function cut(names,blur){        // soft-edged silhouettes of the named things
  const c=mk(PW,PH),x=c.getContext("2d",{willReadFrequently:true});x.fillStyle="#fff";if(blur)x.filter="blur("+blur+"px)";
  for(const n of names){shape(x,OUT[n]);x.fill();}
  if(names.includes("leg1")){x.strokeStyle="#fff";x.lineWidth=2.4;x.beginPath();x.moveTo(1267,574);x.lineTo(1270,587);x.lineTo(1285,595);x.stroke();}
  x.filter="none";return c;
}
const LEGS=["stand","leg1","leg2","leg3","leg4","leg5"];

/* ---------- every surface shines as its material does, and only with the light of this table ---------- */
const WARM=[1.55,.92,.42],COLD=[.32,.62,3.6],DIM=[1.30,.95,.60];      // the lamp, the orb, the room: colours of the same brightness
// how much of a sharp gleam stays sharp and how much a rough surface spreads; its colour, where the painted one is not to be kept
const STUFF={brass:{sharp:.38,soft:.45,hue:[1.56,.89,.26]},steel:{sharp:.30,soft:.50,hue:[1.08,.99,.86]},bone:{sharp:.10,soft:.40,hue:[1.37,.94,.50]},
  stock:{sharp:.25,soft:.35},hide:{sharp:.18,soft:.35},iron:{sharp:.15,soft:.30}};
// Steel in the light of the lamp is painted as yellow as brass, so on the gun and the dagger the place tells what is what:
// the brass, what is no metal, and all the rest of them is steel. Outlines, and lines with their width.
const METAL={
 gun:{brass:[[[18,757],[24,764],[38,768],[50,770],[56,771],[57,784],[63,793],[72,799],[60,800],[40,799],[28,793],[18,784],[14,772]],
   [[204,678],[222,668],[229,666],[230.5,660],[241,654.5],[255,650],[279,650],[279,655],[262,656.5],[250,660],[245,666],[246,671],[255,674.5],[257,680],[256,685],[262,690],[258,695],[240,695.5],[232,694],[224,687],[212,681]],
   [[412.5,716],[411.5,739.5],[418.5,739.5],[421,743.5],[420.5,752.5],[417.5,756],[412.5,754],[400,753],[395,757],[390,753],[388,747],[389.5,739],[393,731.5],[399,725],[406,718.5]],
   {w:4.5,p:[[38,741],[28,746],[21,754],[18.5,761]]},{w:4.5,p:[[104.8,713.1],[119.3,706],[139.8,700],[160.4,693.7],[177.4,689.7],[194.5,689.4],[203,694],[208.2,702.5],[209.6,714.5],[212,724.8]]},
   {w:4.5,p:[[66.4,754.7],[59.5,763.2],[56,768.3],[54.8,776],[57,784.6],[63,792.2],[71.5,795.7],[81.8,794],[95.4,786.3],[112.5,775.2],[129.6,765],[146.7,757.2],[160.4,753.5],[173.2,749.5]]},
   {w:5.5,p:[[413.3,691.7],[404,699],[393,711],[385.4,721.7],[380.4,733.3],[378.3,742.5],[378.3,751],[381.7,758],[388.3,762],[396,763.3]]},{w:6,p:[[420,746.6],[523,761.9]]},{w:6.5,p:[[535,765],[565,769.8]]}],
  rest:[[[79,720],[100,707],[122,696],[140,689],[158,686],[166,680],[175,674],[190,673],[205,674],[212,681],[226,688],[236,694.5],[262,697.5],[281,699],[284,706],[292,712],[320,717],[345,717.5],[357,715],[368,705],[374,695],[374,686],[388,688.5],[401,691],[412,691],[417,691.5],[421.5,694],
    [431.5,688.5],[452,689.5],[465,692],[475,695],[486,698],[500,700.4],[512.5,702],[528,704.2],[551,708],[556.5,711.5],[542,728],[528,744.2],[522.7,749.6],[519.4,757],[524,763],[528,772],[524,775],[500,772],[460,766],[402,763],[385,764],[370,758],[340,753],[310,750],[285,747],[262,736],[258,732],[248,725],[230,722.5],[212,723],[208,700],[196,689],[178,689],[140,699]],
   [[55,760],[62,745],[72,731],[75,733],[66,746],[60,760]],[[183.4,755.5],[187.7,759],[201.4,760.6],[223.6,753.8],[239,745.3],[246.6,735],[244,730],[232,728.2],[215,734.2],[198,743.6]],[[536,763],[543,757],[548,749],[554,744.5],[562,744.8],[560,748],[561,756],[568,759],[567,764]]]},
 dagger:{brass:[[[1374,782],[1379,774],[1392,765],[1439,772],[1481,782],[1487,785],[1491,777],[1500,771.5],[1510,772],[1521,779],[1528,788],[1530,795],[1545,797],[1570,801],[1600,810],[1620,821],[1620,836],[1611,845],[1590,851],[1558,849],[1551,838],[1555,829.5],[1536,819],[1507,816],[1507,803],[1502,805],
    [1470.6,810.5],[1470.6,796],[1439,795.5],[1420,792.7],[1409,793],[1397.6,797.8],[1392,803],[1379,800],[1373,791]]],
  rest:[[[1522,766],[1534,756],[1561,737],[1579,729],[1590,730],[1602,736],[1609,746],[1611,758],[1591,769],[1576,779],[1561,790],[1551,798],[1541,796],[1538,785],[1531,774]]]}};
function age(c,path,least,rest,lamp,orb,facing,clear){  // what is inside the path: brass (greener than least against red, told by its place, or all of it when least is 0), steel, and the rest of it; lamp and orb: where they are and how far they reach
  const m=mk(c.width,c.height),y=m.getContext("2d",{willReadFrequently:true});y.fillStyle=y.strokeStyle="#fff";y.filter="blur(1px)";path(y);y.filter="none";
  const x=c.getContext("2d",{willReadFrequently:true}),w=c.width,h=c.height,im=x.getImageData(0,0,w,h),d=im.data,a=y.getImageData(0,0,w,h).data;
  const place=list=>{y.clearRect(0,0,w,h);y.filter="blur(1.1px)";y.lineCap=y.lineJoin="round";for(const p of list)if(p.w){y.lineWidth=p.w;y.beginPath();p.p.forEach((q,i)=>i?y.lineTo(...q):y.moveTo(...q));y.stroke();}else{shape(y,p);y.fill();}y.filter="none";return y.getImageData(0,0,w,h).data;};
  const mb=least.brass&&place(least.brass),mo=mb&&place(least.rest);
  let y0=h,y1=0,x0=w,x1=0;for(let i=0;i<w*h;i++)if(a[i*4+3]){const X=i%w,Y=i/w|0;x0=Math.min(x0,X);x1=Math.max(x1,X);y0=Math.min(y0,Y);y1=Math.max(y1,Y);}
  const W=x1-x0+1,H=y1-y0+1,v=new Float32Array(W*H),n=new Float32Array(W*H),soft=(a,s)=>gaussCols(gaussRows(a,W,H,s),W,H,s);
  for(let j=0;j<H;j++)for(let i=0;i<W;i++){const k=((j+y0)*w+i+x0)*4,q=a[k+3]/255+1e-4;n[j*W+i]=q;v[j*W+i]=.2126*LIN[d[k]]+.7152*LIN[d[k+1]]+.0722*LIN[d[k+2]]+.25*Math.max(0,LIN[d[k+2]]-LIN[d[k+1]]-.02);}      // blue looks dark: in white light such a point is brighter
  const nb=soft(n,5),mean=soft(v.map((q,i)=>q*n[i]),5).map((q,i)=>q/nb[i]),gleam=v.map((q,i)=>Math.max(0,q-1.35*mean[i])),wide=soft(gleam.map((q,i)=>q*n[i]),4).map((q,i)=>q/nb[i]);
  const shine=(s,i)=>v[i]-gleam[i]+s.sharp*gleam[i]+s.soft*wide[i];
  // clear: every painted line stays and gets crisper, only the brightest gleams are taken back softly, as on metal that was rubbed for years
  const around=r=>{const m=soft(n,r);return soft(v.map((q,i)=>q*n[i]),r).map((q,i)=>q/m[i]);},near1=clear&&around(1.1),far1=clear&&around(3);
  const crisp=i=>{const u=v[i]*Math.exp(clamp(.42*Math.log((v[i]+.012)/(near1[i]+.012)),-.4,.35)+clamp(.14*Math.log((v[i]+.012)/(far1[i]+.012)),-.2,.2));return u/(1+1.25*u);};
  for(let j=0;j<H;j++)for(let i=0;i<W;i++){const X=i+x0,Y=j+y0,k=(Y*w+X)*4,al=a[k+3]/255,q=j*W+i;if(!al)continue;
    const r=d[k],g=d[k+1],b=d[k+2],white=sst(.70,.86,b/(r+1)),B=mb?al*mb[k+3]/255:least?al*sst(least,least+.1,g/(r+1))*sst(1.02,.94,g/(r+1))*(1-white)*sst(12,40,r):al*sst(1.3,.9,b/(r+3)),S=mb?(al-B)*(1-mo[k+3]/255):!least||!rest||rest===STUFF.bone?0:al*white*sst(20,60,g),O=rest?al-B-S:0;
    const up=v[q]/(mean[q]+.002),spots=noise(X*.11+w,Y*.11),fine=noise(X*.45,Y*.45+50),tar=clamp(sst(.40,.70,spots)*.7+.5*(fine-.4),0,1)*sst(2,1.1,up);      // tarnish stays where hands do not rub
    const [nx,ny]=facing?facing(X,Y):[0,0],near=([lx,ly,far])=>{const p=lx-X,q=ly-Y,m=Math.hypot(p,q)+1;return far*far/(m*m+far*far)*(facing?Math.max(0,(nx*p+ny*q)/m*.85+.2):1);},L=near(lamp),R=.55*near(orb);
    const kb=(.40+.40*sst(.8,1.9,up))*(1-.42*tar),ks=(.62+.22*sst(1,2,up))*(1-.3*tar),grain=.86+.28*noise(X*1.3+5,Y*1.3),vb=clear?crisp(q)*(1-.38*tar)*grain*.92:kb*shine(STUFF.brass,q),vs=clear?crisp(q)*(1-.25*tar)*grain:ks*shine(STUFF.steel,q),vo=clear?crisp(q)*.95:rest?shine(rest,q):0,sum=.45+L+R,hot=sst(.12,.4,v[q]);
    const fold=least?0:sst(1,.4,up);                                                 // in a fold the light goes from brass to brass and gets browner
    const old=facing?(.45+1.1*L+R)/.95:1,cold=Math.max(sst(.62,.80,b/(r+1)),sst(36,14,r+g+b));
    for(let c=0;c<3;c++){const e=LIN[d[k+c]],light=(.45*DIM[c]+L*WARM[c]+R*COLD[c])/sum,brass=(STUFF.brass.hue[c]*(1-tar)+[1.50,.90,.38][c]*tar)*(1-fold)+[2.24,.73,.06][c]*fold,own=e/(v[q]+1e-5);
      const other=!rest?0:rest.hue?rest.hue[c]*light*.8+own*.2*(1-cold)+rest.hue[c]*light*.2*cold:own*(1-cold)+cold*DIM[c]*light;
      d[k+c]=enc(e*(1-B-S-O)+B*vb*brass*(.35*DIM[c]+.65*light)+S*vs*(mb?[1.14,.98,.80][c]*(1-hot)+[1.22,.97,.70][c]*hot:STUFF.steel.hue[c]*(.5+.5*light))+O*vo*old*other);}}
  x.putImageData(im,0,0);return c;
}
const STEM=[[204,402],[203.5,409],[206.5,415.5],[203.5,425],[204.5,434],[209,447.5],[209,461],[199,472.5],[192,485],[191,500],[193.5,520],[200,545],[206,572],[206.5,590],
  [230.5,590],[232,570],[238.5,545],[245,520],[248,500],[247,485],[242,472.5],[232.5,462.5],[232,447.5],[236.5,435],[238,425],[235,417],[238,411],[238,402]];
const KNOB=[[474,626],[482,626],[489,634],[491,642],[488,652],[481,656],[474,655]];
const CROWN=[[1384,592],[1391,560],[1399,536],[1409,520],[1424,504],[1440,494],[1470,486],[1510,481],[1546,480],[1580,487],[1601,500],[1621,522],[1636,548],[1646,580],[1649,612]];
function agedPicture(c){         // both lights as the things see them: the left ones stand farther from the orb than in upstream's picture, the right ones from the lamp
  const box=(x,X,Y,W,H)=>x.fillRect(X,Y,W,H),L=[[223,330,300],[1140,300,170]],R=[[413,330,420],[1330,300,250]],part=n=>x=>{shape(x,OUT[n]);x.fill();},{iron,stock,bone,hide}=STUFF;
  age(c,x=>{shape(x,STEM);x.fill();part("lamp")(x);},0,null,...L,null,true);
  age(c,x=>{box(x,286,400,196,32);shape(x,KNOB);x.fill();},9,iron,...L);
  {const q=makeCase(),t=mk(PW,PH),x=t.getContext("2d");x.imageSmoothingQuality="high";x.drawImage(q.c,q.x,q.y,q.w,q.h);x.globalCompositeOperation="destination-out";x.drawImage(cut(["gun"],.6),0,0);c.getContext("2d").drawImage(t,0,0);}
  age(c,x=>{box(x,1225,338,180,236);box(x,1240,170,170,95);for(const n of LEGS)part(n)(x);},0,null,R[0],[1330,300,120],null,true);
  age(c,part("gun"),METAL.gun,stock,...L,null,true);
  age(c,x=>{part("skull")(x);shape(x,CROWN);x.fill();},9,bone,...R,(X,Y)=>{const p=(X-1516)/140,q=(Y-620)/140,m=Math.max(1,Math.hypot(p,q));return [p/m,q/m];});
  age(c,part("dagger"),METAL.dagger,hide,...R,null,true);
  age(c,x=>{part("watch")(x);x.lineWidth=16;x.lineJoin="round";x.beginPath();CHAIN.forEach((q,i)=>i?x.lineTo(...q):x.moveTo(...q));x.stroke();
    x.globalCompositeOperation="destination-out";x.beginPath();x.ellipse(W0.x,W0.y,W0.a*.985,W0.b*.985,W0.rot,0,7);x.fill();},0,null,...L);
  return c;
}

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
  const d=px.data,N=PW*TR,E=2e-4,Y=new Float32Array(N);
  for(let i=0,j=T0*PW*4;i<N;i++,j+=4)Y[i]=.2126*LIN[d[j]]+.7152*LIN[d[j+1]]+.0722*LIN[d[j+2]];
  // where things stand on the wood, the light is read only from the wood beside them
  const mc=cut([...Object.keys(OUT)],0),mx=mc.getContext("2d");mx.strokeStyle="#fff";mx.lineJoin="round";mx.lineWidth=9;
  for(const n in OUT){shape(mx,OUT[n]);mx.stroke();}
  mx.lineWidth=24;mx.beginPath();CHAIN.forEach((q,i)=>i?mx.lineTo(...q):mx.moveTo(...q));mx.stroke();
  const md=mx.getImageData(0,T0,PW,TR).data,W=new Float32Array(N),V=new Float32Array(N);
  for(let i=0;i<N;i++){W[i]=1-md[i*4+3]/255+1e-4;V[i]=Y[i]*W[i];}
  const a=gaussCols(gaussRows(V,PW,TR,12),PW,TR,30),b=gaussCols(gaussRows(W,PW,TR,12),PW,TR,30),P=new Float32Array(N);
  for(let i=0;i<N;i++){const l=a[i]/b[i];P[i]=clamp((Y[i]+E)/(l+E),.05,4.5);}
  // colour of dark and light grain, read from the free boards in the middle
  const nb=14,s=new Float32Array(nb*4),bin=t=>clamp((Math.log(t)+2.2)/3.4*(nb-1),0,nb-1.001);
  for(let y=20;y<TR-10;y++)for(let x=700;x<1000;x++){const i=y*PW+x,j=(i+T0*PW)*4,q=Math.round(bin(P[i]))*4;for(let c=0;c<3;c++)s[q+c]+=LIN[d[j+c]];s[q+3]+=Y[i];}
  const hue=new Float32Array(nb*3);for(let q=0;q<nb;q++)for(let c=0;c<3;c++)hue[q*3+c]=s[q*4+3]>0?s[q*4+c]/s[q*4+3]:[1.9,.85,.25][c];
  // painted things keep their own light: how much of each point belongs to a thing
  const od=cut(Object.keys(OUT),.8).getContext("2d").getImageData(0,T0,PW,TR).data,A=new Float32Array(N);
  for(let i=0;i<N;i++)A[i]=od[i*4+3]/255;
  const cc=mk(PW,PH),cx=cc.getContext("2d",{willReadFrequently:true});cx.filter="blur(2px)";cx.lineWidth=20;cx.lineCap=cx.lineJoin="round";cx.beginPath();CHAIN.forEach((q,i)=>i?cx.lineTo(...q):cx.moveTo(...q));cx.stroke();
  const cd=cx.getImageData(0,T0,PW,TR).data;
  for(let i=0;i<N;i++){const k=cd[i*4+3]/255;if(k)A[i]=Math.max(A[i],k*sst(1.15,2.1,(Y[i]+E)/(a[i]/b[i]+E))*sst(.36,.46,d[(i+T0*PW)*4+1]/(d[(i+T0*PW)*4]+1)));}
  const h0=[0,1,2].map(c=>{let q=0,n=0;for(let i=0;i<nb;i++){q+=s[i*4+c];n+=s[i*4+3];}return q/n;});
  return {A,hue,bin,h0,P};
}
/* ---------- the wood: upstream's own seven boards, made longer ---------- */
const hash=(i,j)=>{let h=Math.imul(i,374761393)+Math.imul(j,668265263)|0;h=Math.imul(h^h>>>13,1274126177);return((h^h>>>16)>>>0)/4294967296};
const BANDS=[576,612,658,685,710,785,885,941].map(v=>v-T0);     // the joints between the boards
const FREE=[690,1192];           // here nothing stands on the painted table and no lamp is mirrored in it
function longer(w,h){            // every board is continued with pieces of itself, every second one turned by half a circle, each a little longer or shorter and cut along the line where it fits best
  const {P}=wood,o=new Float32Array(w*h);
  for(let b=0;b+1<BANDS.length;b++){const y0=BANDS[b],y1=Math.min(h,BANDS[b+1]),n=y1-y0,R=rnd(77+b*31),lap=56;let X=-Math.floor(R()*200),end=X,last=[],turn=true,from=0,L=0,k=1;
    const read=(y,u)=>{const i=u|0,j=(y+y0)*PW+from+i;return P[j]+(P[j+1]-P[j])*(u-i);},at=(y,i)=>{const f=turn?sst(2,5,Math.min(y,n-1-y)):0;return (f<1?read(y,i*k)*(1-f):0)+(f?read(n-1-y,(L-1-i)*k)*f:0);};      // the joints stay as they are
    while(end<w){
      L=240+Math.floor(R()*160);k=.8+.4*R();turn=!turn;const first=!last.length;let best=1e9,pick=0;
      for(let t=0;t<(first?1:26);t++){from=FREE[0]+Math.floor(R()*(FREE[1]-FREE[0]-L*k));if(last.length>1&&Math.abs(last[0]-from)<45)continue;
        let e=0;for(let y=0;y<n;y+=2)for(let i=0;i<lap&&!first;i+=2){const p=end-lap+i;if(p>=0&&p<w)e+=(o[(y+y0)*w+p]-at(y,i))**2;}
        if(e<best){best=e;pick=from;}}
      if(pick)from=pick;
      X=first?end:end-lap;const seam=new Float32Array(n).fill(-9);
      if(!first){const E=new Float32Array(n*lap),B=new Int8Array(n*lap);                            // the cheapest cut from the top of the board to its bottom
        for(let y=0;y<n;y++)for(let i=0;i<lap;i++){const p=X+i,v=p>=0&&p<w?(o[(y+y0)*w+p]-at(y,i))**2:0;let m=0,q=0;if(y){m=1e9;for(let a=-1;a<2;a++){const r=i+a;if(r>=3&&r<lap-3&&E[(y-1)*lap+r]<m){m=E[(y-1)*lap+r];q=a;}}}E[y*lap+i]=v+m;B[y*lap+i]=q;}
        let i=3;for(let a=3;a<lap-3;a++)if(E[(n-1)*lap+a]<E[(n-1)*lap+i])i=a;for(let y=n-1;y>=0;y--){seam[y]=i;i+=B[y*lap+i];}}
      for(let y=0;y<n;y++)for(let i=0;i<L;i++){const p=X+i;if(p<0||p>=w)continue;const q=(y+y0)*w+p,f=first?1:sst(seam[y]-2.5,seam[y]+2.5,i);o[q]=o[q]*(1-f)+at(y,i)*f;}
      end=X+L;last=[...last,from].slice(-2);}}
  return o;
}
function marks(w,h){             // what the years have left on the table: scratches, cuts, dents, rings of mugs, burns. Red: pale scratch, green: dark, blue: depth
  const layer=()=>{const c=mk(w,h);return c.getContext("2d",{willReadFrequently:true});},pale=layer(),dark=layer(),deep=layer(),R=rnd(1885),near=FL/(PH-YH),far=FL/(T0+DY-YH);
  const put=(x,z,f,...on)=>{for(const c of on){c.setTransform(FL/z,0,-x*FL/z/z,-FL/z/z,w/2+x*FL/z,YH+FL/z-T0-DY);f(c);}};              // the table around (x,z) as the camera sees it
  const spot=()=>{const z=Math.sqrt(near*near+R()*(far*far-near*near));return [(R()-.5)*2*z,z];};
  const line=(l,a,b,wd,al)=>c=>{c.globalAlpha=al;c.lineWidth=wd;c.lineCap="round";c.beginPath();c.moveTo(-l/2*Math.cos(a),-l/2*Math.sin(a));c.quadraticCurveTo(b,b,l/2*Math.cos(a),l/2*Math.sin(a));c.stroke();};
  for(let i=0;i<1700;i++){const [x,z]=spot(),along=R()<.55,a=along?(R()-.5)*.5:R()*Math.PI,f=line(.04+.42*R()*R(),a,(R()-.5)*.016,.0014+.0028*R(),.2+.7*R()*R());put(x,z,f,pale,deep);}
  for(let i=0;i<60;i++){const [x,z]=spot(),a=R()*Math.PI,l=.05+.2*R(),b=(R()-.5)*.03*l,wd=.0035+.005*R();put(x,z,line(l,a,b,wd,.75),dark,deep);put(x,z,line(l,a,b,wd*2.6,.3),pale);}
  for(let i=0;i<260;i++){const [x,z]=spot(),r=.004+.016*R()*R(),e=.5+.5*R(),t=R()*3;put(x,z,c=>{c.rotate(t);c.beginPath();c.ellipse(0,0,r,r*e,0,0,7);c.globalAlpha=.75;c.fill();},deep);put(x,z,c=>{c.rotate(t);c.beginPath();c.ellipse(0,0,r,r*e,0,0,7);c.globalAlpha=.22;c.fill();},dark);}
  const ring=(x,z,r,a,al)=>{for(let k=0;k<5;k++)put(x,z,c=>{c.globalAlpha=al*(.45+.6*R());c.lineWidth=.004+.007*R();c.beginPath();const s=a+R()*5;c.arc((R()-.5)*.006,(R()-.5)*.006,r+(R()-.5)*.008,s,s+1.5+3*R());c.stroke();},dark);};
  for(const [x,z,r,al] of [[-2.05,3.75,.125,.5],[-1.86,3.62,.125,.35],[-3.1,4.5,.13,.45],[.62,3.5,.12,.35],[2.35,3.45,.125,.5],[2.95,4.3,.13,.45],[-.75,4.7,.12,.4]])ring(x,z,r,R()*6,al);
  for(const [x,z,r] of [[-2.55,3.3,.030],[2.75,3.75,.036],[.35,5.0,.035],[-3.9,5.1,.04]])for(let k=0;k<6;k++)put(x+(R()-.5)*r,z+(R()-.5)*r,c=>{c.globalAlpha=.24;c.beginPath();c.ellipse(0,0,r*(.4+.8*R()),r*(.4+.7*R()),R()*3,0,7);c.fill();},dark);
  return [pale,dark,deep].map(c=>{const d=c.getImageData(0,0,w,h).data,o=new Float32Array(w*h);for(let i=0;i<o.length;i++)o[i]=d[i*4+3]/255;return o;});
}
// An old dark table, used for many years: the ridges of its grain are rubbed, its varnish is worn off in places and at the
// edges of the boards, dirt sits in its pores and joints, and it is covered with scratches.
function makeTable(w){
  const h=PH-T0-DY,F=()=>new Float32Array(w*h),T=longer(w,h),G=F(),K=F(),H=F(),Sx=F(),Sz=F(),[pale,dark,deep]=marks(w,h);let sum=0;
  for(let y=0;y<h;y++){const z=FL/(y+.5+T0+DY-YH);let b=0;while(b+1<BANDS.length-1&&y>=BANDS[b+1])b++;const edge=Math.min(y-BANDS[b],BANDS[b+1]-y)/(FL/z/z);      // how far it is to the next joint
    for(let X=0;X<w;X++){const j=y*w+X,u=(X-w/2)*z/FL,g=T[j],t=(1.35*g/(1+.35*g))**.9,line=noise(X*.05+b*31,y*1.4)+.7*noise(X*.13+9,y*2.9+b)-.85;      // painted gleams are no colour of the wood; line: its finest fibres
      const rub=.60*noise(u*.7+41+b*7,z*1.3+17)+.30*noise(u*3.1+9,z*8)+.20*(t-.8)+.22*Math.exp(-Math.max(0,edge)/.02)+.04*(3.6-z),bare=sst(.50,.66,rub),dirt=sst(.50,.78,noise(u*1.1+70,z*2.2+90));
      T[j]=t*Math.exp(.75*line+.5*(hash(b,3)-.5)+.5*(noise(u*.5+b*9,z*2.6)-.5)-.45*dirt)*(1+.9*pale[j])*(1-.7*dark[j]);sum+=T[j];
      K[j]=Math.max(.75*bare*sst(.45,1.1,t),.7*pale[j]);G[j]=(1-.72*bare)*(.35+.65*noise(u*4+b*5,z*14))*(.22+.78*sst(.25,1.45,t))*(1+.6*line)*(1-.8*pale[j])*(1-.7*dark[j]);
      H[j]=.0018*t+.0009*line-.008*deep[j];}}
  for(let i=0;i<w*h;i++)T[i]*=MEAN*w*h/sum;
  for(let y=0;y<h;y++){const z=n=>FL/(n+T0+DY-YH+.5),a=Math.max(0,y-1),b=Math.min(h-1,y+1),dz=z(a)-z(b),dx=2*z(y)/FL;                    // how steep it is, to the right and away
    for(let X=1;X<w-1;X++){const j=y*w+X;Sx[j]=(H[j+1]-H[j-1])/dx;Sz[j]=(H[a*w+X]-H[b*w+X])/dz;}}
  return {T,G,K,Sx,Sz};
}
// the lamp: the bulbs light the table from under the shade, the glass around them glows too.
// the orb: a glowing ball in a cup, the cup keeps its own shadow around the foot.
const spots=(n,r,f)=>Array.from({length:n},(_,i)=>{const a=i*2.39996,d=r*Math.sqrt((i+.5)/n);return f(d*Math.cos(a),d*Math.sin(a),d);});   // points spread evenly over a round light
const LIGHTS={
  lamp:{at:[218,641],pts:spots(18,.40,(x,z,d)=>[x,.80+.12*(1-d*d/.16),z]),hue:[1,.54,.185],I:.22,gloss:4.4,shine:[1,.24,.03]},
  orb:{at:[1322,672],pts:spots(9,.20,(x,z,d)=>[x,1+Math.sqrt(.05-d*d),z]),hue:[.06,.16,1],I:.40,gloss:1.4,shine:[.07,.15,1]}};
const ROOM={x:.9,z:2.9,h:1.5,I:1.1,hue:[1,.60,.30]};
const MEAN=.787;               // of the painted wood against the light on it
const ALB=[.018,.0032,.00045],BARE=[.026,.0083,.0018],EXPO=5.2;     // varnished wood and bare old wood: almost black, one sees what the varnish mirrors
// The things as bodies, so that their shadows have depth. One unit is the height of the camera above the table.
const ball=(x,h,z,a,b,c)=>[0,x,h,z,a,b,c],drum=(x,z,a,c,h0,h1)=>[1,x,z,a,c,h0,h1],block=(x0,x1,z0,z1,h,lean)=>[2,x0,x1,z0,z1,h,lean];
const rod=(a,b,r)=>{const n=Math.ceil(Math.hypot(b[0]-a[0],b[1]-a[1],b[2]-a[2])/r);return Array.from({length:n+1},(_,i)=>ball(...a.map((v,k)=>v+(b[k]-v)*i/n),r,r,r));};
function dark(B,sx,sh,sz,X,Z){   // does one of the bodies keep the light at (sx,sh,sz) off the table at (X,Z)?
  for(let i=0;i<B.length;i+=7){const p1=B[i+1],p2=B[i+2],p3=B[i+3],p4=B[i+4],p5=B[i+5],p6=B[i+6];
    if(B[i]===0){const px=(X-p1)/p4,py=-p2/p5,pz=(Z-p3)/p6,dx=(sx-X)/p4,dy=sh/p5,dz=(sz-Z)/p6,t=clamp(-(px*dx+py*dy+pz*dz)/(dx*dx+dy*dy+dz*dz),0,1),a=px+t*dx,b=py+t*dy,c=pz+t*dz;if(a*a+b*b+c*c<1)return true;}
    else if(B[i]===1){const px=(X-p1)/p3,pz=(Z-p2)/p4,dx=(sx-X)/p3,dz=(sz-Z)/p4,t0=p5/sh,t1=Math.min(1,p6/sh);if(t0<t1){const t=clamp(-(px*dx+pz*dz)/(dx*dx+dz*dz),t0,t1),a=px+t*dx,c=pz+t*dz;if(a*a+c*c<1)return true;}}
    else{const x=X-p6*(Z-p3)-p1,dx=(sx-X)-p6*(sz-Z)||1e-9,z=Z-p3,dz=sz-Z||1e-9,a=-x/dx,b=(p2-p1-x)/dx,c=-z/dz,d=(p4-p3-z)/dz;if(Math.max(0,Math.min(a,b),Math.min(c,d))<Math.min(1,p5/sh,Math.max(a,b),Math.max(c,d)))return true;}}
  return false;
}
function bodies(cx){              // read from the picture: a point (x,y) of it that stands on the table is at depth FL/(y+DY-YH)
  const at=(o,x,y)=>{const z=FL/(y+DY-YH);return [(o+x-cx)*z/FL,z];},[lx,lz]=at(Lx,218,641),[bx,bz]=at(Lx,317,691),[cX]=at(Lx,475,691),[ox,oz]=at(Rx,1322,672),[sx]=at(Rx,1520,707);
  const feet=[[1243,664],[1303,690],[1293,660],[1355,658],[1384,625]].map(p=>at(Rx,...p));
  return {
    lamp:[drum(lx,lz,.21,.21,0,.03),drum(lx,lz,.10,.10,0,.09),drum(lx,lz,.055,.055,0,.7)],
    others:[block(bx,cX,bz,bz+.38,.667,-.63),drum(bx+.10,bz+.2,.12,.12,.6,.86),ball(cX+.02,.12,bz+.04,.03,.03,.03),            // the clockwork, its springs, its side screw
      ball(sx,.27,4.16,.315,.30,.36),ball(sx-.22,.16,3.98,.17,.17,.17),drum(sx-.19,3.95,.15,.13,0,.16)],                       // the skull, its cheek, its jaw
    stand:[drum(ox,oz,.05,.05,.2,.75),ball(ox,.80,oz,.235,.10,.235),ball(ox,1,oz,.235,.235,.235),drum(ox,oz,.16,.13,.17,.24),...feet.flatMap(([x,z])=>rod([ox+(x-ox)*.35,.2,oz+(z-oz)*.35],[x,.025,z],.028))],
    board:[drum(.02,3.2,.645,.44,0,.07),drum(.02,3.2,.58,.37,.07,.13),block(-.595,.595,3.12,3.26,1.59,0)]};
}
function lightTable(){           // light and gloss of both lights on the table, without the board and with it; half size
  const w=Math.ceil(Wb/2)+1,h=Math.ceil((PH-T0-DY)/2)+1,H=Math.ceil(PH/2),cx=Wb/2;
  const layer=(f,blur)=>{const c=mk(w,H),x=c.getContext("2d",{willReadFrequently:true});x.filter="blur("+blur+"px)";x.setTransform(.5,0,0,.5,0,0);f(x);const d=x.getImageData(0,0,w,H).data,o=new Float32Array(w*H);for(let i=0;i<o.length;i++)o[i]=d[i*4+3]/255;return o;};
  const L=(x,n)=>{x.save();x.translate(Lx,DY);for(const k of n){shape(x,OUT[k]);x.fill();}x.restore();},R=(x,n)=>{x.save();x.translate(Rx,DY);for(const k of n){shape(x,OUT[k]);x.fill();}x.restore();};
  // low things: outline and height above the table
  const low=[{h:.115,m:layer(x=>L(x,["gun"]),1)},{h:.062,m:layer(x=>L(x,["watch"]),1)},{h:.035,m:layer(x=>R(x,["dagger"]),1)},
    {h:.02,m:layer(x=>{x.save();x.translate(Lx,DY);x.lineWidth=7;x.lineJoin="round";x.beginPath();CHAIN.forEach((q,i)=>i?x.lineTo(...q):x.moveTo(...q));x.stroke();x.restore();},1)}];
  const all=x=>{L(x,["lamp","machine","gun","watch"]);R(x,[...LEGS,"skull","dagger"]);},foot=x=>{x.save();x.translate(cx-364,0);round(x,STAND);x.fill();x.restore();};
  const [touch,near,far,wide]=[1.5,5,14,45].map(b=>layer(all,b)),[near2,far2]=[5,14].map(b=>layer(foot,b));
  const at=(m,X,Y)=>{X=X/2|0;Y=Y/2|0;return X<0||Y<0||X>=w||Y>=H?0:m[Y*w+X];};
  const o={w,h};for(const k of ["ld","ls","od","os","ao","room","Ld","Ls","Od","Os","Ao"])o[k]=new Float32Array(w*h);
  const src=(l,G)=>{const z=FL/(l.at[1]+DY-YH),x=(l.at[0]+G-cx)*z/FL;return l.pts.map(p=>({x:x+p[0],h:p[1],z:z+p[2],x0:x,z0:z}));};
  const B=bodies(cx),flat=(...b)=>Float64Array.from(b.flat(2)),board=flat(B.board),lamp={S:src(LIGHTS.lamp,Lx),solid:flat(B.lamp,B.others,B.stand)},orb={S:src(LIGHTS.orb,Rx),solid:flat(B.others),orb:true};
  const lobe=(s2,m)=>Math.exp(-s2/(2*m*m))/(2*Math.PI*m*m),q=[0,0,0,0];
  for(let j=0;j<h;j++){const Y=T0+DY+j*2+.5,z=FL/(Y-YH);
    for(let i=0;i<w;i++){const X=i*2+.5,x=(X-cx)*z/FL,k=j*w+i,vl=1/Math.hypot(x,1,z),vy=vl,on=at(near,X,Y)>.98||at(wide,X,Y)<.004;
      const one=l=>{q.fill(0);const n=l.S.length;let free=1;
        if(!on)for(let i=1;i<n;i+=3){const s=l.S[i],dx=s.x-x,dz=s.z-z,D=Math.sqrt(dx*dx+dz*dz)||1e-3;let sh=0;       // low things: every third point of the light will do
          for(const b of low){const m=b.h*D/s.h;for(let q=1;q<=6;q++){const e=m*(q-.4)/6/D,gz=z+dz*e;sh=Math.max(sh,at(b.m,cx+(x+dx*e)*FL/gz,YH+FL/gz)*(1-.35*q/6));}}
          free-=.9*sh/(n/3);}
        for(const s of l.S){
        const dx=s.x-x,dz=s.z-z,r2=dx*dx+dz*dz+s.h*s.h,r=Math.sqrt(r2),d=Math.hypot(s.x0-x,s.z0-z);
        const v=dark(l.solid,s.x,s.h,s.z,x,z)?.04*free:free,vb=dark(board,s.x,s.h,s.z,x,z)?.04*v:v;
        const shade=l.orb?.12+.88*sst(.35,1.7,d):1-.5*sst(2.1,3.8,d);
        const E=s.h/(r2*r)*shade/n;q[0]+=E*v;q[2]+=E*vb;
        const hx=dx/r-x*vl,hy=s.h/r+vy,hz=dz/r-z*vl,s2=(hx*hx+hz*hz)/(hy*hy),vh=(hx*-x*vl+hy*vy+hz*-z*vl)/Math.hypot(hx,hy,hz),F=.04+.96*Math.pow(1-vh,5);
        const P=(.8*lobe(s2,.06)+.2*lobe(s2,.12))*F/(4*Math.max(vy,.12))*shade/r2/n;q[1]+=P*v;q[3]+=P*vb;}};
      one(lamp);[o.ld[k],o.ls[k],o.Ld[k],o.Ls[k]]=q;one(orb);[o.od[k],o.os[k],o.Od[k],o.Os[k]]=q;
      const d2=(x-ROOM.x)**2+(z-ROOM.z)**2,under=(m,d)=>at(m,X,Y-d)*sst(-.35,.45,at(m,X,Y-d)-at(m,X,Y+d));  // in front of a thing, not behind it
      o.ao[k]=(1-.6*under(near,5))*(1-.35*under(far,14))*(1-.6*under(touch,3));o.Ao[k]=o.ao[k]*(1-.7*under(near2,5))*(1-.4*under(far2,14));
      o.room[k]=ROOM.I*ROOM.h/Math.pow(ROOM.h*ROOM.h+d2,1.5);
    }}
  for(const k of ["ld","ls","Ld","Ls","od","os","Od","Os"])o[k]=gaussCols(gaussRows(o[k],w,h,.8),w,h,1.6);      // between the points of a light its shadow is even
  return o;
}
// where the things touch the table, in the picture: no light gets in there, so nothing floats
const TOUCH={left:[[[137,638],[150,643],[175,645],[205,646],[235,645],[282,643]],[[272,690],[452,690],[476,688]],                         // the lamp, the clockwork
    [[22,782],[31,791],[42,796],[66,796],[88,792],[115,776],[145,760],[166,753]],[[176,766],[192,771],[210,770],[228,763],[246,753]],      // the gun: its butt, the guard, the barrel
    [[262,740],[279,747],[300,762],[340,770],[375,770],[402,760],[440,759.5],[500,769],[530,775],[534,788],[543,790],[549,781],[561,777],[566,780],[575,787],[584,779],[600,764],[610,768],[626,756]],
    [[230,836],[250,850],[270,856],[295,859],[320,858],[345,853],[368,846],[390,838]],CHAIN],
  right:[[[1231,658],[1236,664],[1243,665],[1251,660]],[[1291,683],[1300,690],[1312,688]],[[1285,654],[1293,661]],[[1345,654],[1351,659],[1361,657]],[[1380,622],[1385,626]],    // the feet of the orb
    [[1392,726],[1404,734],[1430,741],[1455,745],[1490,745],[1518,735],[1523,729],[1575,728],[1604,726]],                                   // the skull
    [[1374,789],[1392,800],[1410,790]],[[1509,816],[1540,823],[1553,830],[1551,840],[1557,847],[1580,849],[1611,843],[1619,834]],            // the dagger: its guard, grip and blade
    [[1556,796],[1576,777],[1606,758],[1621,752],[1629,734],[1642,727]],[[1250,948],[1340,919],[1420,881],[1500,839]]]};
function contact(rows){          // 1 where a thing presses on the table, fading out within a few pixels
  const o=new Float32Array(Wb*rows).fill(1);
  for(const [wide,soft,dark,down] of [[5,1.1,.92,1],[13,4,.62,3],[34,12,.42,8]]){const c=mk(Wb,rows),x=c.getContext("2d",{willReadFrequently:true});x.filter="blur("+soft+"px)";x.lineJoin=x.lineCap="round";
    for(const [side,X] of [["left",Lx],["right",Rx]])for(const p of TOUCH[side]){x.setTransform(1,0,0,1,X,down-T0);x.lineWidth=p===CHAIN?wide*.6:wide;x.beginPath();p.forEach((q,i)=>i?x.lineTo(...q):x.moveTo(...q));x.stroke();}
    const d=x.getImageData(0,0,Wb,rows).data;for(let i=0;i<o.length;i++)o[i]*=1-dark*d[i*4+3]/255;}
  return o;
}
function reflections(o,A,rows){  // what is left of the varnish mirrors a quarter of what stands on it at this low angle, softer with every pixel away from the foot
  const m=[0,1,2].map(()=>new Float32Array(Wb*rows));
  for(let X=0;X<Wb;X++)for(let y=0,foot=-1;y<rows;y++){if(A[y*Wb+X]>.6){foot=y;continue;}
    const d=y-foot,up=foot-d;if(foot<0||up<0||A[up*Wb+X]<.6)continue;
    for(let c=0;c<3;c++)m[c][y*Wb+X]=.24*Math.exp(-d/28)*LIN[o[((up+T0+DY)*Wb+X)*4+c]];}
  return m.map(a=>gaussCols(gaussRows(a,Wb,rows,2.5),Wb,rows,2.2));
}
// The air around the lamp and the orb glows: brightest at the glass, then fading without an end that one could see.
const DOME=[[43,401],[43,389],[51,384],[55,365],[64,342],[78,317],[97,297],[120,278],[150,262],[180,251],[205,243],[247,241],[262,249],[290,262],[318,279],[345,304],[365,326],[377,340],[389,366],[395,389],[395,401],[340,407],[227,408],[120,406]];
const FINIAL=[[205,244],[211,231],[221,228],[219,218],[224,206],[230,206],[236,218],[233,228],[241,231],[247,242]],COILS=[[340,343],[352,338],[400,338],[412,343],[411,350],[420,380],[430,405],[441,430],[312,430],[318,410],[340,392],[360,352]];
const CASE=[[270,429],[475,429],[475,505],[472,505],[472,610],[280,610],[280,505],[270,505]],BALL={x:1329.75,y:312,a:88,b:81};
const AIR={lamp:{hue:[1,.21,.004],fade:[[.034,10],[.018,28],[.0010,60]]},orb:{hue:[0,.010,1],fade:[[.0035,8],[.0055,26],[.0002,60]]}};      // read from main-menu.png
function airGlow(o){
  const h=T0+DY,mid=Math.round(Wb/2),R=rnd(1701),fall=l=>Float32Array.from({length:Wb},(_,d)=>l.fade.reduce((s,[k,r])=>s+k*Math.exp(-d/r),-2e-6)),lamp=fall(AIR.lamp),orb=fall(AIR.orb);
  const toDome=(x,y)=>{let m=1e9,out=false;for(let i=0;i<DOME.length;i++){const [a,b]=DOME[i],[c,d]=DOME[(i+1)%DOME.length],u=c-a,v=d-b,t=clamp(((x-a)*u+(y-b)*v)/(u*u+v*v),0,1);
    m=Math.min(m,(x-a-t*u)**2+(y-b-t*v)**2);if(u*(y-b)-v*(x-a)<0)out=true;}return out?Math.sqrt(m):0;};
  const at=(f,d)=>{const i=Math.min(Wb-2,d|0);return Math.max(0,f[i]+(f[i+1]-f[i])*(d-i));};
  // the things stay painted: those with an outline, and all that is brighter than the air
  const c=mk(Wb,h),t=c.getContext("2d",{willReadFrequently:true});t.filter="blur(.6px)";
  t.setTransform(1,0,0,1,Lx,DY);for(const q of [DOME,FINIAL,CASE,STEM,OUT.lamp,COILS]){t.globalAlpha=q===COILS?.5:1;shape(t,q);t.fill();}t.globalAlpha=1;      // one sees through the coils
  t.setTransform(1,0,0,1,Rx,DY);for(const q of [OUT.stand,CROWN]){shape(t,q);t.fill();}t.beginPath();t.ellipse(BALL.x,BALL.y,BALL.a,BALL.b,0,0,7);t.fill();
  const body=t.getImageData(0,0,Wb,h).data,G=new Float32Array(Wb*h*3),a=new Float32Array(Wb*h);
  for(let y=0;y<h;y++)for(let X=0;X<Wb;X++){const i=y*Wb+X,l=at(lamp,toDome(X-Lx,y-DY)),p=X-Rx-BALL.x,q=y-DY-BALL.y,b=at(orb,Math.max(0,Math.hypot(p,q)*(1-1/(Math.hypot(p/BALL.a,q/BALL.b)||1))));let e=0;
    for(let q=0;q<3;q++){const v=G[i*3+q]=l*AIR.lamp.hue[q]+b*AIR.orb.hue[q];e+=LIN[o[i*4+q]]-1.7*v;}
    if(y-DY>406&&X-Lx<312)e=0;                                                      // under the shade there is only air beside the outlines
    a[i]=Math.max(body[i*4+3]/255,sst(.0006,.002,e));}
  // dark folds inside of a thing belong to it
  const far=(m,sign)=>{const n=new Float32Array(m.length),k=3;for(const [p,q] of [[m,1],[n,Wb]]){const s=p.slice();for(let i=k*q;i<s.length-k*q;i++){let v=s[i];for(let j=-k;j<=k;j++)v=Math.max(v*sign,s[i+j*q]*sign)*sign;n[i]=v;}}return n;};
  const full=far(far(a.map(v=>v>.5?1:0),1),-1);
  for(let i=0;i<Wb*h;i++){const f=Math.max(a[i],full[i]);if(f<1)for(let q=0;q<3;q++)o[i*4+q]=Math.floor(o[i*4+q]*f+255*Math.pow(G[i*3+q],1/2.2)*(1-f)+R());}      // rounded at random, or a dark glow would show its steps as rings
}
function makeScene(){
  const rows=PH-T0-DY,c=mk(Wb,PH),x=c.getContext("2d",{willReadFrequently:true});x.fillStyle="#000";x.fillRect(0,0,Wb,PH);
  const mid=Math.round(Wb/2);
  x.save();x.beginPath();x.rect(0,0,mid,PH);x.clip();x.drawImage(dial.clean,Lx,DY);x.restore();
  x.save();x.beginPath();x.rect(mid,0,Wb-mid,PH);x.clip();x.drawImage(dial.clean,Rx,DY);x.restore();
  const im=x.getImageData(0,0,Wb,PH),o=im.data,A=new Float32Array(Wb*rows),{A:OA,hue,bin}=wood,{T,G,K,Sx,Sz}=makeTable(Wb);
  for(let y=0;y<rows;y++)for(let X=0;X<Wb;X++){const p=X<mid?X-Lx:X-Rx;if(p>=0&&p<PW)A[y*Wb+X]=OA[y*PW+p];}
  const E=lightTable(),layer=()=>{const c=mk(Wb,PH),t=c.getContext("2d");const im=t.createImageData(Wb,PH);return {c,t,im,d:im.data};},lampT=layer(),orbT=layer(),shade=layer();
  const {lamp:La,orb:Oa}=LIGHTS,kd=EXPO/Math.PI,w=E.w,seat=(l,G)=>{const z=FL/(l.at[1]+DY-YH);return [(l.at[0]+G-Wb/2)*z/FL,z];},[lx,lz]=seat(La,Lx),[ox,oz]=seat(Oa,Rx),mirror=reflections(o,A,rows),free=contact(rows);
  for(let y=0;y<rows;y++){const j=y>>1,fy=(y&1)/2,far=y<2?.35+.4*y:1,z=FL/(y+T0+DY-YH+.5);           // the far edge of a table is round, not a knife
    for(let X=0;X<Wb;X++){const i=X>>1,fx=(X&1)/2,a=j*w+i,w0=(1-fx)*(1-fy),w1=fx*(1-fy),w2=(1-fx)*fy,w3=fx*fy,g=m=>m[a]*w0+m[a+1]*w1+m[a+w]*w2+m[a+w+1]*w3;
      const t=T[y*Wb+X],q=bin(t),b=q|0,f=q-b,open=free[y*Wb+X],gl=G[y*Wb+X]*EXPO*open,room=g(E.room)*open,ao=g(E.ao),Ao=g(E.Ao),J=y*Wb+X,px=(X+.5-Wb/2)*z/FL,bare=K[J];
      const rl=clamp(1-(Sx[J]*(lx-px)+Sz[J]*(lz-z))/.85,.15,2.2)*open,ro=clamp(1-(Sx[J]*(ox-px)+Sz[J]*(oz-z))/1.05,.15,2.2)*open;          // what leans towards a light is brighter
      const ld=g(E.ld)*La.I*ao**.5*rl,ls=g(E.ls)*La.I*La.gloss*gl*rl,od=g(E.od)*Oa.I*ao**.5*ro,os=g(E.os)*Oa.I*Oa.gloss*gl*ro,rm=room*ao;
      const Ld=g(E.Ld)*La.I*Ao**.5*rl,Ls=g(E.Ls)*La.I*La.gloss*gl*rl,Od=g(E.Od)*Oa.I*Ao**.5*ro,Os=g(E.Os)*Oa.I*Oa.gloss*gl*ro,Rm=room*Ao;
      const k=((y+T0+DY)*Wb+X)*4,al=A[y*Wb+X];
      for(let c=0;c<3;c++){
        const alb=(ALB[c]*(hue[b*3+c]*(1-f)+hue[b*3+3+c]*f)/wood.h0[c]*(1-bare)+BARE[c]*bare)*t;
        const l=(alb*ld*kd*La.hue[c]+ls*La.shine[c])*far,r=(alb*od*kd*Oa.hue[c]+os*Oa.shine[c])*far,m=alb*rm*kd*ROOM.hue[c]*far;
        const n=mirror[c][J]*far*Math.min(1,G[J])*open,v=l+r+m+n,V=(alb*(Ld*La.hue[c]+Od*Oa.hue[c]+Rm*ROOM.hue[c])*kd+Ls*La.shine[c]+Os*Oa.shine[c])*far+n;
        o[k+c]=enc(v*(1-al)+LIN[o[k+c]]*al);
        lampT.d[k+c]=enc(l);orbT.d[k+c]=enc(r);shade.d[k+c]=enc((V/v)*(1-al)+al);
      }
      o[k+3]=shade.d[k+3]=255;lampT.d[k+3]=orbT.d[k+3]=255*(1-al);
    }}
  airGlow(o);
  x.putImageData(im,0,0);for(const l of [lampT,orbT,shade])l.t.putImageData(l.im,0,0);
  return {c,lampT:lampT.c,orbT:orbT.c,shade:shade.c};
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
  const full=mk(PW,PH),fx=full.getContext("2d");fx.drawImage(clean,0,0);fx.imageSmoothingQuality="high";fx.drawImage(O,x0,y0,w,h);
  return {clean:full,O,x0,y0,w,h};
}

/* ---------- the clockwork: four wheels, one train ---------- */
function opening(c){             // the window in the case, everything in front of it stays painted
  shape(c,[[334.9,508],[358,508],[359,511.8],[443,511.2],[444.5,507.6],[458.4,507.6],[458.4,618.6],[441.6,620.2],[439.8,615.2],[361,620.8],[358.8,630.5],[348.6,632],[344.2,628],[346.8,621],[342,618.2],[334.9,622.6]]);
}
// N teeth, m tooth size; two wheels mesh only if m is the same and the distance is m(N1+N2)/2
const MF=68.05*2/52,MB=53.9*2/51;
const WH={
  small:{N:20,m:MF,x:372.5,y:534.5,kind:"cup"},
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
const BRONZE=[.60,.325,.135],GRIME=[.030,.020,.012];
function makeWheel(w){           // cut out of old plate, turned on a lathe; dirt sits in the corners, the teeth are rubbed bright
  const rp=w.m*w.N/2,tip=rp+w.m*.92,root=rp-w.m*1.1,R=Math.ceil(tip+2),n=2*R*Q,H=new Float32Array(n*n),tx=new Float32Array(n*n*7);
  const spokes=w.kind==="spokes",rim=spokes?root-5.2:0,hub=6.5,plate=29.8,groove=33.2,mark=w.kind==="disc"&&engraving();
  for(let j=0;j<n;j++)for(let i=0;i<n;i++){
    const x=(i+.5)/Q-R,y=(j+.5)/Q-R,r=Math.hypot(x,y),a=Math.atan2(y,x);
    let p=a*w.N/TW;p=Math.abs(p-Math.round(p));
    const half=.226+(rp-r)/w.m*.095;                         // a tooth is wider at the root
    const side=(half-p)*TW*r/w.N,out=Math.min(tip-r,side);
    let d=Math.max(root-r,out);if(root-r<0&&out<0)d=out;
    if(spokes){let web=1e9;for(let s=0;s<5;s++){const b=s*TW/5,c=Math.cos(b),q=Math.sin(b),al=x*c+y*q;if(al>0)web=Math.min(web,Math.abs(-x*q+y*c)-1.25-.02*r);}d=Math.min(d,Math.max(r-rim,-web,hub-r));}
    let h=1.1*sst(0,1,d),own=BRONZE,dirt=0,m=1;
    if(spokes&&r>rim-.3&&r<root)h+=.45*sst(rim,rim+1,r)*sst(root+.4,root-1,r);
    const spots=noise(x*.17+40+w.N,y*.17+11),fine=noise(x*1.7+w.N,y*1.7+5),turn=noise(r*2.3,w.N+3),edge=Math.max(sst(1.5,.3,d),sst(root-.5,tip,r)*.55);
    if(mark&&r<groove+.6){                                   // the engraved plate in the middle, a dark groove around it
      const pit=sst(plate-.3,plate+.3,r)*sst(groove+.5,groove-.3,r);h+=.8*Math.sqrt(1-Math.min(1,r/plate)**2*.9)-2*pit;
      if(r<plate){m=1.25*mark(x,y);own=[.60,.36,.180];}dirt=pit;
    }else dirt=clamp(.9*sst(.52,.76,spots)*(1-edge)-.35*fine+.10,0,.8);
    H[j*n+i]=h+.03*turn+.05*fine+.10*spots;const k=(j*n+i)*7;
    m*=.70+.34*edge+.20*(turn-.5)+.25*(fine-.5);
    tx[k]=clamp(d*Q*.5+.5,0,1);for(let c=0;c<3;c++)tx[k+3+c]=own[c]*m*(1-dirt)+GRIME[c]*(mark&&r<groove+.6?.4:2.2)*dirt;tx[k+6]=.43+.28*dirt-.10*edge;
  }
  for(let j=1;j<n-1;j++)for(let i=1;i<n-1;i++){const k=(j*n+i)*7;tx[k+1]=-(H[j*n+i+1]-H[j*n+i-1])*Q/2;tx[k+2]=-(H[j*n+n+i]-H[j*n-n+i])*Q/2;}
  return Object.assign(w,{R,n,tx});
}
const PLATE=[366.5,596,1.2];     // the engraved plate in main-menu.png: its middle, and how much larger it is there
function engraving(){            // its drawing with the painted light taken out; the case hides the lower part, there the opposite half stands in
  const n=84,x0=PLATE[0]-n/2,y0=PLATE[1]-n/2,d=caseArt.getContext("2d").getImageData(x0,y0,n,n).data,Y=new Float32Array(n*n),W=new Float32Array(n*n),mark=new Float32Array(n*n);
  for(let j=0;j<n;j++)for(let i=0;i<n;i++){const X=i+.5-n/2,Z=j+.5-n/2,r=Math.hypot(X,Z),k=(j*n+i)*4;if(r<35&&r>13&&Z<19-X*.05){W[j*n+i]=1;Y[j*n+i]=.2126*LIN[d[k]]+.7152*LIN[d[k+1]]+.0722*LIN[d[k+2]];}}
  const bl=a=>gaussCols(gaussRows(a,n,n,6),n,n,6),b=bl(Y),wb=bl(W);
  for(let i=0;i<n*n;i++)mark[i]=W[i]?clamp(Y[i]*wb[i]/b[i],.2,2.2):0;
  for(let i=0;i<n*n;i++)if(!W[i])mark[i]=W[n*n-1-i]?mark[n*n-1-i]:1;
  return (x,y)=>{const u=x*PLATE[2]+n/2-.5,v=y*PLATE[2]+n/2-.5,i=u|0,j=v|0,f=u-i,e=v-j,k=j*n+i;return (mark[k]*(1-f)+mark[k+1]*f)*(1-e)+(mark[k+n]*(1-f)+mark[k+n+1]*f)*e;};
}
// what metal of this colour and roughness sends to the eye: the lamp itself, its shade as a wide soft light above on the left,
// a little from the table below; dull is the part that scatters like rust or dirt
const KL=(()=>{const v=[-.36,-.74,.57],l=Math.hypot(...v);return v.map(c=>c/l)})(),GLOWS=[1.32,.935,.58];
function lit(nx,ny,l,r,gc,b,rough,dull,shade,out){
  const z=1/Math.sqrt(nx*nx+ny*ny+1),x=nx*z,y=ny*z,nl=Math.max(0,x*l[0]+y*l[1]+z*l[2]),nh=Math.max(0,(x*l[0]+y*l[1]+z*(l[2]+1))/Math.sqrt(2+2*l[2]));
  const a=rough*rough,q=nh*nh*(a*a-1)+1,sp=Math.min(6,a*a/(4*q*q))*nl,rx=2*z*x,ry=2*z*y;
  const sky=.045+.62*sst(-.15,1,-ry*.8-rx*.5)+.13*sst(.15,.95,ry),v=(1-dull)*(sp*2.1*shade+sky*(.35+.65*shade))+(.10+1.3*dull)*nl*shade+.10*dull;
  out[0]=r*v*GLOWS[0];out[1]=gc*v*GLOWS[1];out[2]=b*v*GLOWS[2];
}
const GB={x:334,y:503,w:126,h:134,Z:2};
let gBack,gFront,gCv,hubs,caseArt,winMask;
function wheelsInit(){
  for(const k in WH)makeWheel(WH[k]);
  const w=GB.w*GB.Z,h=GB.h*GB.Z;gBack=mk(w,h);gFront=mk(w,h);gCv=mk(w,h);
  {const c=mk(w,h),t=c.getContext("2d");t.setTransform(GB.Z,0,0,GB.Z,-GB.x*GB.Z,-GB.y*GB.Z);opening(t);t.lineWidth=2;t.fill();t.stroke();const m=t.getImageData(0,0,w,h).data;winMask=Uint8Array.from({length:w*h},(_,i)=>m[i*4+3]>0?1:0);}
  for(const c of [gBack,gFront]){c.t=c.getContext("2d");c.im=c.t.createImageData(w,h);}
  // round smooth middle parts look the same at any angle: they stay the painted ones of main-menu.png
  const spot=(X,Y,R,cx,cy,r)=>{const Z=8,n=Math.ceil(r+2)*2,k=r/R,c=mk(n*Z,n*Z),t=c.getContext("2d");t.imageSmoothingQuality="high";t.setTransform(Z,0,0,Z,n/2*Z,n/2*Z);
    t.filter="blur("+.3*Z+"px)";t.beginPath();t.arc(0,0,r,0,7);t.fill();t.filter="none";t.globalCompositeOperation="source-in";t.drawImage(caseArt,-X*k,-Y*k,PW*k,PH*k);return {c,x:cx-n/2,y:cy-n/2,s:n,r};};
  hubs={small:spot(364.6,520,23.2,WH.small.x,WH.small.y,20.6),big:spot(366.4,595.8,14.2,WH.big.x,WH.big.y,11),ring:spot(397.6,542.2,12,WH.ring.x,WH.ring.y,9.4)};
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
      lit(nx,ny,KL,smp[3],smp[4],smp[5],smp[6],0,Math.max(.06,sd),out);
      // metal turned on a lathe: two bright fans that stay in place while the wheel turns
      const rx=X-q.x,ry=Y-q.y,rr=Math.hypot(rx,ry)||1,fan=Math.pow((rx*KL[0]+ry*KL[1])/rr/.823,2);
      const k=(j*W+i)*4,f=(.70+1.05*fan*fan)*(1.25-.0046*(X-337)-.0030*(Y-507))*(over?.55:1);
      d[k+3]=255*al;for(let u=0;u<3;u++)d[k+u]=enc(out[u]*f);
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

/* ---------- the case of the clockwork: upstream's own from main-menu.png, where it is painted larger ---------- */
function makeCase(){
  caseArt=mk(PW,PH);const m=caseArt.getContext("2d",{willReadFrequently:true});m.drawImage(mm,0,0);
  age(caseArt,x=>{x.fillRect(236,398,280,310);},9,STUFF.iron,[180,290,330],[1180,300,170],null,true);
  {const im=m.getImageData(236,398,280,310),d=im.data;                                              // old rust is brown, not orange
    for(let i=0;i<d.length;i+=4){const e=[LIN[d[i]],LIN[d[i+1]],LIN[d[i+2]]],v=.2126*e[0]+.7152*e[1]+.0722*e[2],k=.6;for(let c=0;c<3;c++)d[i+c]=enc(1.75*(e[c]*(1-k)+v*[1.50,.895,.42][c]*k));}
    m.putImageData(im,236,398);}
  const Z=4,x0=262,y0=424,w=220,h=272,c=mk(w*Z,h*Z),t=c.getContext("2d"),put=(a,b,p,q,X,Y,W,H)=>t.drawImage(caseArt,a,b,p,q,Math.round((X-x0)*Z),Math.round((Y-y0)*Z),Math.round(W*Z),Math.round(H*Z));t.imageSmoothingQuality="high";
  put(240,399.5,57,88,270,429.5,47.75,75.5);put(243,487.5,53,132,280.5,505,37.25,120);put(243,570,53,48,270,624.5,47.75,70);                    // the side of the case, its foot
  const at=[[399.5,429.5],[420,448.75],[459,478.75],[487,505],[622,621],[652,648],[687,675],[706,692]];for(let i=1;i<at.length;i++)put(296,at[i-1][0],206,at[i][0]-at[i-1][0],317,at[i-1][1],158.75,at[i][1]-at[i-1][1]);      // its front; the screws stay round
  // where wheels turn the window is emptied, the small dim wheels behind them stay
  t.setTransform(Z,0,0,Z,-x0*Z,-y0*Z);t.save();opening(t);t.clip();
  {const e=mk(w*Z,h*Z),y=e.getContext("2d");y.setTransform(Z,0,0,Z,-x0*Z,-y0*Z);const f=y.createRadialGradient(385,545,8,395,560,80);f.addColorStop(0,"#0d0805");f.addColorStop(1,"#040302");y.fillStyle=f;y.fillRect(x0,y0,w,h);
    y.globalCompositeOperation="destination-out";y.filter="blur("+2*Z+"px)";y.beginPath();y.ellipse(431,603,17,15,0,0,7);y.fill();t.drawImage(e,x0,y0,w,h);}
  t.restore();
  t.globalCompositeOperation="source-atop";const f=t.createLinearGradient(300,430,476,600);f.addColorStop(0,"rgba(0,0,0,0)");f.addColorStop(1,"rgba(0,0,0,.30)");t.fillStyle=f;t.fillRect(x0,y0,w,h);      // farther from the lamp
  return {c,x:x0,y:y0,w,h};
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
