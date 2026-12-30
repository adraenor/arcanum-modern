/* Cuts the calculated table into the pictures of game/modern-ui. */
const WIDTH=3346;                // 32:9 at 941 rows; narrower screens show its middle
const AXIS=8;                    // the stand's axis is 4 px right of the middle in main-menu.png and stays there

async function start(pictures){
  bg=await load(pictures.background);mm=await load(pictures.main);
  const read=c=>{bg=c;px=c.getContext("2d").getImageData(0,0,PW,PH);};
  read(bestPicture());wood=makeWood();read(agedPicture(bg));dial=makeDial();wheelsInit();
  Wb=WIDTH+AXIS;ox=(Wb-PW)/2;Lx=ox+70;Rx=ox-120;      // one place for the things on every screen
}
function stillScene(c){          // everything behind the board, with the wheels and the hands at rest
  g=c.getContext("2d");
  wheels(0);g.save();g.translate(Lx,DY);g.imageSmoothingQuality="high";g.drawImage(gCv,GB.x,GB.y,GB.w,GB.h);hands(new Date(2026,0,1,10,9,36));g.restore();
  const o=mk(WIDTH,PH);o.getContext("2d").drawImage(c,0,0);return o;
}
function boardShade(c){          // the light that the board takes off the table: rows 605 to 941, half size, multiplied
  const o=mk(WIDTH/2,168),x=o.getContext("2d");x.imageSmoothingQuality="high";x.fillStyle="#fff";x.fillRect(0,0,o.width,1);x.drawImage(c,0,605,WIDTH,336,0,0,o.width,168);return o;
}
async function board(picture){   // the board, its stand, and the gun and the dagger in front of them
  mm=await load(picture);plaque=makePlaque();return putFront();
}
async function layers(pictures){
  await start(pictures);
  const made=makeScene(),light=glows(made);          // the glow first: the painted hands must not shine through
  return {"menu-scene.png":stillScene(made.c),"menu-board-shade.png":boardShade(made.shade),"menu-board.png":await board(pictures.main),"menu-board-plain.png":await board(pictures.plain),
    "menu-clockwork.png":clockwork(),...light};
}
