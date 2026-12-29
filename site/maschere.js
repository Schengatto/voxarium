// The masks of the tones and the logo. `base` is the folder of the images, different in the app and on the website.
const MASCHERA=(()=>{
const TONI=["neutro","caldo","narratore","allegro","entusiasta","triste","arrabbiato","spaventato","sussurrato","ironico","solenne","professionale"];
return{base:"/f/",
immagine(t,classe="maschera"){return`<img class="${classe}" src="${this.base}${TONI.includes(t)?t:"neutro"}.webp" alt="" width="220" height="271">`},
logo(classe="logo"){return`<img class="${classe}" src="${this.base}logo.webp" alt="Voxarium" width="560" height="410">`}}})();
