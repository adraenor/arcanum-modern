/* Cuts the calculated table into the pictures of game/modern-ui. */
const WIDTH=3346;                // 32:9 at 941 rows; narrower screens show its middle
const AXIS=8;                    // the stand's axis is 4 px right of the middle in main-menu.png and stays there

async function start(pictures){
  bg=await load(pictures.background);mm=await load(pictures.main);
  const c=mk(PW,PH),x=c.getContext("2d",{willReadFrequently:true});x.drawImage(bg,0,0);px=x.getImageData(0,0,PW,PH);
  wood=makeWood();dial=makeDial();wheelsInit();
  Wb=WIDTH+AXIS;ox=(Wb-PW)/2;Lx=ox+70;Rx=ox-120;      // one place for the things on every screen
}
function stillScene(){           // everything behind the board, with the wheels and the hands at rest
  const c=makeScene().c;g=c.getContext("2d");
  wheels(0);g.save();g.translate(Lx,DY);g.imageSmoothingQuality="high";g.drawImage(gCv,GB.x,GB.y,GB.w,GB.h);hands(new Date(2026,0,1,10,9,36));g.restore();
  const o=mk(WIDTH,PH);o.getContext("2d").drawImage(c,0,0);return o;
}
async function board(picture){   // the board, its stand, and the gun and the dagger in front of them
  mm=await load(picture);plaque=makePlaque();return putFront();
}
async function layers(pictures){
  await start(pictures);
  return {"menu-scene.png":stillScene(),"menu-board.png":await board(pictures.main),"menu-board-plain.png":await board(pictures.plain),
    "menu-clockwork.png":clockwork(),...glows()};
}
