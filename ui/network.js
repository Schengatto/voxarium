// The Network page: whether another device can really get here, and what to do when it can't.
const reachPanel=i=>{
  const wall=el('div',{class:'wallbox',role:'status'}),seen=el('p',{class:'aiuto reach',role:'status'}),box=el('div',{class:'reachable'},seen);
  const guests=l=>{const inside=l.filter(g=>g.inside),out=l.filter(g=>!g.inside),names=x=>x.map(g=>g.address).join(', ');
    const t=inside.length?_(`Collegati da quando l’accesso è acceso: ${names(inside)}.`,`Connected since access was turned on: ${names(inside)}.`)
      :out.length?_(`${names(out)} è arrivato fin qui, ma senza la chiave: inquadra di nuovo il codice, o copia tutto l’indirizzo.`,`${names(out)} got here, but without the key: scan the code again, or copy the whole address.`)
      :_('In attesa del primo dispositivo…','Waiting for the first device…');
    seen.classList.toggle('ok',!!inside.length);if(seen.textContent!==t)seen.textContent=t};
  const paint=f=>{
    if(f.state!=='closed'&&f.state!=='blocked'){wall.replaceChildren();return}
    wall.replaceChildren(el('div',{class:'wall'},
      el('h3',{},_('Windows non lascia entrare gli altri dispositivi','Windows doesn’t let other devices in')),
      el('p',{},f.public?_('Il suo firewall chiude la porta, e considera pubblica la rete a cui sei collegato. Se è quella di casa o dell’ufficio, puoi consentire l’accesso anche qui. Su una rete di un bar o di un hotel non farlo.','Its firewall keeps the port closed, and treats the network you are on as public. If it is your home or office network, you can allow access here too. Don’t do it on the network of a café or a hotel.')
        :_('Il suo firewall chiude la porta: finché resta così, telefono e altri PC non vedono nulla. Basta consentirlo una volta.','Its firewall keeps the port closed: until that changes, phones and other PCs see nothing. Allowing it once is enough.')),
      el('button',{class:'tasto',onclick:prova(async()=>{paint(await api('firewall_open'));wall.replaceChildren(el('p',{class:'reach ok'},_('Fatto: ora riprova dall’altro dispositivo.','Done: now try again from the other device.')))})},_('Consenti l’accesso','Allow access')),
      el('p',{class:'aiuto'},_('Windows chiede conferma. Se la sua finestra non compare, cercala nella barra delle applicazioni. La regola vale solo per Voxarium, sulla porta 8766 e per gli indirizzi di reti private.','Windows asks for confirmation. If its window doesn’t show up, look for it in the taskbar. The rule is only for Voxarium, on port 8766 and for addresses of private networks.'))))};
  const help=el('details',{class:'reachhelp'},el('summary',{},_('Dall’altro dispositivo non si apre?','Doesn’t it open on the other device?')),el('ul',{},
    el('li',{},_('Deve essere sulla stessa rete di questo computer: sul telefono spegni i dati mobili e la VPN, e controlla il nome del Wi‑Fi.','It must be on the same network as this computer: on a phone turn off mobile data and VPN, and check the name of the Wi‑Fi.')),
    el('li',{},_('Le reti «ospiti», e alcuni ripetitori, non fanno parlare i dispositivi tra loro. Usa il Wi‑Fi principale.','“Guest” networks, and some repeaters, don’t let devices talk to each other. Use the main Wi‑Fi.')),
    el('li',{},_('L’indirizzo comincia con http, senza la s. Se il browser aggiunge la s da solo, riscrivilo per intero.','The address starts with http, without the s. If the browser adds the s by itself, type it in full.')),
    el('li',{},_('Un antivirus con un suo firewall può bloccare la porta 8766: consenti Voxarium anche lì.','An antivirus with its own firewall can block port 8766: allow Voxarium there too.')),
    el('li',{class:'linux',hidden:true},_('Su Linux, se usi ufw: ','On Linux, if you use ufw: '),el('code',{},'sudo ufw allow from 192.168.0.0/16 to any port 8766 proto tcp'))));
  box.append(help);guests(i.guests||[]);
  api('firewall').then(f=>{paint(f);if(f.system==='linux')help.querySelector('.linux').hidden=false}).catch(()=>{});
  const again=setInterval(async()=>{if(!box.isConnected)return clearInterval(again);if(document.hidden)return;try{const n=await api('invito');if(n.attivo)guests(n.guests||[])}catch{}},3000);
  return[wall,box]};
