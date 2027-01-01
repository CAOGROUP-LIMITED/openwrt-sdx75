'use strict';
'require view';
'require rpc';
'require poll';
const statusCall = rpc.declare({object:'fm190',method:'status',reject:true});
// Private UI 0.10.0-dev. Keep only this page's last 12 samples.
let previous, cell, lastTime, source;
const series={rx:[],tx:[],RSRP:[],RSRQ:[],SNR:[]};
function clearHistory() {
 previous=null;
 for(const a of Object.values(series))a.length=0;
}
function push(a,x) {
 if(!Number.isFinite(x)){a.length=0;return;}
 a.push(x);
 if(a.length>12)a.shift();
}
function rate(x) {
 const units=['B/s','KiB/s','MiB/s','GiB/s','TiB/s','PiB/s','EiB/s'];
 let i=0;
 while(x>=1024 && i<units.length-1){x/=1024;i++;}
 return x.toFixed(1)+' '+units[i];
}
function trends(d,t,line) {
 const id=JSON.stringify([d.nci,d.pci,d.arfcn,d.tac_hex,d.deployment]);
 const table=E('table',{'class':'table'});
 function plot(key,label,format,zero) {
  const a=series[key];
  if(!a.length)return;
  const low=Math.min(...a), high=Math.max(...a), bottom=zero?0:low;
  const summary=format(a[a.length-1])+' · '+a.length+' '+t('点','samples')+' · '+format(low)+' – '+format(high);
  const row=line(label,summary);
  const svg=(tag,attrs)=>{
   const node=document.createElementNS('http://www.w3.org/2000/svg',tag);
   for(const [k,v] of Object.entries(attrs))node.setAttribute(k,v);
   return node;
  };
  const graph=svg('svg',{width:'100%',height:40,viewBox:'0 0 240 40',preserveAspectRatio:'none',role:'img','aria-label':label+' '+a.map(format).join(', ')});
  const points=a.map((v,i)=>[236-(a.length-1-i)*21,high===bottom?(zero?36:20):36-32*(v-bottom)/(high-bottom)]);
  graph.appendChild(svg('path',{d:'M4 36H236 M4 20H236 M4 4H236',stroke:'currentColor',opacity:0.15}));
  graph.appendChild(svg('polyline',{points:points.map(p=>p.join(',')).join(' '),fill:'none',stroke:'currentColor','stroke-width':2,'vector-effect':'non-scaling-stroke'}));
  for(const [cx,cy] of points)graph.appendChild(svg('circle',{cx,cy,r:1.9,fill:'currentColor'}));
  row.lastElementChild.appendChild(graph);
  table.appendChild(row);
 }
 plot('rx',t('↓ 接收速率','↓ Receive rate'),rate,true);
 plot('tx',t('↑ 发送速率','↑ Transmit rate'),rate,true);
 for(const [name,value,min,max,unit] of [['RSRP',d.rsrp_dbm,-156,-31,' dBm'],['RSRQ',d.rsrq_db,-43,20,' dB'],['SNR',d.snr_tenth_db,-230,400,' dB']]) {
  if(cell!==id)series[name].length=0;
  push(series[name],Number.isFinite(value)&&value>=min&&value<=max?value:null);
  plot(name,name+t(' 趋势',' trend'),v=>(name==='SNR'?(v/10).toFixed(1):v)+unit,false);
 }
 cell=id;
 if(!table.children.length)return [];
 return [E('div',{'class':'cbi-section',id:'fm190-history'},[
  E('h3',{},t('流量与信号趋势','Traffic and signal history')),
  E('p',{},t('仅保留本页最近 12 次采样，约每 5 秒一次。各行独立缩放，右侧为最新值。数值依次为当前值、采样数、最低值和最高值。',
   'Last 12 samples on this page, about 5 s apart. Each row scales independently, newest at right. Values: latest, sample count, minimum and maximum.')),table])];
}
function diagnostics(d,t,line,elapsed) {
 const unknown=t('未知','Unknown');
 const table=E('table',{'class':'table'});
 const add=(k,v)=>table.appendChild(line(k,v));
 const links=d.links.filter(l=>l.linked===true);
 const stable=d.ipa===true;
 const valid=stable && links.length && links.every(l=>/^rmnet_data(?:[0-7]|15|16)$/.test(l.name)) && new Set(links.map(l=>l.name)).size===links.length;
 add(t('硬件流量卸载','Hardware flow offload'),unknown+' · '+t('无硬件命中计数','No hardware hit counters'));
 add('rmnet_ipa0',stable?t('检测到父接口','Parent detected'):d.ipa===false?t('未确认稳定父接口','No stable parent confirmed'):unknown);
 add(t('已确认归属 IPA','IPA parent verified'),stable && d.links.length && d.links.every(l=>typeof l.linked==='boolean') && (!links.length || valid)?links.length+' / '+d.links.length:unknown);
 // Compare only matching channel sets. A reset must not resemble a traffic spike.
 const current=valid && !d.lab && typeof BigInt==='function' && links.every(l=>[l.rx,l.tx].every(x=>typeof x==='string' && /^\d{1,20}$/.test(x) && BigInt(x)<=BigInt('18446744073709551615')))
  ? new Map(links.map(l=>[l.name,[BigInt(l.rx),BigInt(l.tx)]])):null;
 let change=unknown, down=null, up=null;
 let note=!current?t('缺少可核对的实机通道计数','No verifiable device counters'):
  !previous?t('等待下一次采样','Waiting for next sample'):t('通道变化或计数回退，重新采样','Channel change or counter reset; resampling');
 if(current && previous && current.size===previous.size) {
  let rx=BigInt(0),tx=BigInt(0);
  for(const [name,[a,b]] of current) {
   const old=previous.get(name);
   if(!old || a<old[0] || b<old[1]) { rx=null; break; }
   rx+=a-old[0]; tx+=b-old[1];
  }
  if(rx!==null) {
   change='↓ '+rx+' B · ↑ '+tx+' B';
   if(elapsed>0){
    down=Number(rx)/elapsed; up=Number(tx)/elapsed;
    note=t('已确认归属的通道，间隔 ','Verified channels, interval ')+elapsed.toFixed(2)+' s';
   }else note=t('采样间隔无效','Invalid sample interval');
  }
 }
 previous=current;
 push(series.rx,down); push(series.tx,up);
 add(t('速率采样','Rate sampling'),note);
 add(t('通道流量增量','RMNET byte change'),change);
 add(t('两版候选网卡方案','Both candidate builds'),t('标准 r8125 · 实验加速版禁止加载','Standard r8125 · Do not load the experimental driver'));
 add(t('r8125 模块加载','r8125 module loaded'),unknown);
 add(t('网卡驱动绑定','NIC driver binding'),unknown);
 add(t('网卡校验和 / TSO','NIC checksum / TSO'),unknown);
 add(t('IPA / IOSS 硬件通路','IPA / IOSS hardware path'),unknown);
 return E('div',{'class':'cbi-section','id':'fm190-accel'},[
  E('h3',{},t('硬件加速诊断','Hardware acceleration')),
  E('p',{},t('模块存在不代表已加载或绑定。接口归属和相邻采样的字节增量都不能证明流量由硬件转发。',
   'A module on disk may not be loaded or bound. Neither interface links nor byte changes between samples prove hardware forwarding.')),
  table]);
}
function panel(d) {
 if(!d || !Array.isArray(d.links) || d.links.some(l=>!l || typeof l.name!=='string')) {
  clearHistory(); d=null;
 }
 const zh = (document.documentElement.lang || navigator.language).toLowerCase().startsWith('zh');
 const t=(cn,en)=>zh?cn:en;
 // Use native LuCI status tables; leave presentation to the installed theme.
 const box=E('div',{'class':'cbi-section'});
 const table=E('table',{'class':'table'});
 box.appendChild(table);
 const line=(a,b)=>E('tr',{'class':'tr'},[E('td',{'class':'td left','width':'33%'},[a]),E('td',{'class':'td left'},[String(b)])]);
 if (!d || !Array.isArray(d.links)) return E('p',{'role':'alert'},t('状态服务不可用','Status service unavailable'));

 // Explicitly label simulated measurements and preserve unavailable values.
 const label=(v)=>({present:t('已插入','Present'),absent:t('未插入','Absent'),registered:t('已注册','Registered'),searching:t('搜索中','Searching'),denied:t('注册被拒','Denied'),idle:t('未注册','Idle'),error:t('错误','Error'),connected:t('已连接','Connected'),disconnected:t('未连接','Disconnected'),suspended:t('已暂停','Suspended')})[v]||t('未知','Unknown');
 if(d.lab)table.appendChild(line(t('数据来源','Source'),t('仿真 · 非实机','Simulation only')));
 const now=performance.now(), elapsed=(now-lastTime)/1000;
 const origin=JSON.stringify([!!d.lab,d.version]);
 if(source!==origin || elapsed>15)clearHistory();
 lastTime=now; source=origin;
 const accel=diagnostics(d,t,line,elapsed);
 table.appendChild(line('SIM',label(d.sim)));
 table.appendChild(line(t('蜂窝注册','Registration'),label(d.registration)));
 table.appendChild(line(t('数据业务','Packet service'),label(d.packet_service)));
 // Do not confuse an assigned IP address with verified Internet access.
 const s=d.stats||{}, mask=d.lab===true?d.mask:s.address_mask;
 const valid=Number.isInteger(mask)&&mask>=0&&mask<=3;
 for(const [family,bit] of [['IPv4',1],['IPv6',2]]) {
  const detail=!valid?t('未知','Unknown'):d.lab?label(mask&bit?'connected':'disconnected'):(mask&bit?t('已有地址','Address assigned'):t('未分配地址','No address'));
  table.appendChild(line(family,detail));
 }
 const reason=({lost:t('链路中断','Link lost'),restart:t('服务重新发现','Service rediscovery'),manual:t('手动停止','Stopped manually')})[s.reason];
 if(reason)table.appendChild(line(t('状态原因','Reason'),reason));
 if(Number.isInteger(s.retry_in)&&s.retry_in>=0&&s.retry_in<=3600)table.appendChild(line(t('距离重试（采样时）','Retry in (sample)'),s.retry_in+' s'));
 const bytes=x=>typeof x==='string'&&/^[0-9]{1,21}$/.test(x)?x.replace(/\B(?=(\d{3})+(?!\d))/g,',')+' B':'—';
 table.appendChild(line(t('通道累计流量','Interface counters'),'↓ '+bytes(s.rx_total)+' · ↑ '+bytes(s.tx_total)));
 table.appendChild(line(t('运营商' ,'Operator'),d.operator||'—'));
 table.appendChild(line(t('已识别 NR 频段','Recognized NR bands'),(Array.isArray(d.nr_bands)?d.nr_bands:[]).join(' / ')||'—'));
 for(const [name,value,unit] of [['RSRP',d.rsrp_dbm,'dBm'],['RSRQ',d.rsrq_db,'dB'],['SNR',d.snr_tenth_db,'dB']])
  table.appendChild(line('NR '+name,Number.isFinite(value)?(name==='SNR'?(value/10).toFixed(1):value)+' '+unit:'—'));
 for(const [key,val] of [['NR-ARFCN',d.arfcn],['PCI',d.pci],['TAC (hex)',d.tac_hex],['NCI',d.nci]])table.appendChild(line(key,val??'—'));
 const pref=d.profile||{};
 if(pref.valid)table.appendChild(line(t('保存的偏好（未应用）','Saved preferences (inactive)'),[pref.mode,pref.deployment,pref.band].map(v=>String(v||'auto').toUpperCase()).join(' · ')));
 table.appendChild(line(t('实际组网','Serving mode'),['sa','nsa','lte'].includes(d.deployment)?d.deployment.toUpperCase():t('未知','Unknown')));
 if(Array.isArray(d.carriers)&&d.carriers.length)table.appendChild(line(t('载波聚合','Carriers'),d.carriers.slice(0,8).filter(v=>typeof v==='string'&&/^[Bn][0-9]{1,3}$/.test(v)).join(' + ')||'—'));
 for(const l of d.links) {
 table.appendChild(line(l.name,(d.ipa===true && l.linked===true?'IPA':t('归属未确认','Unverified parent'))+' · MTU '+(l.mtu??'—')+' · ↓ '+(l.rx??'—')+' B · ↑ '+(l.tx??'—')+' B'));

 }
 if(!d.links.length)box.appendChild(E('p',{},t('暂无数据通道','No data interfaces')));
 for(const z of (Array.isArray(d.thermal)?d.thermal:[]).filter(z=>z&&Number.isFinite(z.mc)))table.appendChild(line(t('温区 ','Zone ')+z.zone+(z.sensor?' · '+z.sensor:''),(z.mc/1000).toFixed(1)+' °C'));
 table.appendChild(line(t('只读服务','Read only'),d.version||'—'));
 const runtime=d.runtime ?? s.runtime;
 if(runtime && typeof runtime==='object') {
  const info=[];
  if(typeof runtime.version==='string' && runtime.version.trim())info.push(runtime.version.trim());
  if(runtime.observer===true)info.push(t('只读观察模式','Observer mode'));
  if(info.length)table.appendChild(line('fm190d',info.join(' · ')));
 }
 return E('div',{},[box,...trends(d,t,line),accel]);
}
return view.extend({load(){return statusCall().catch(()=>null);},render(data){clearHistory();const body=E('div',{},[panel(data)]);poll.add(async()=>{body.replaceChildren(panel(await statusCall().catch(()=>null)));},5);return E('div',{},[E('h2',{},'FM190W-GL · UI 0.10.0-dev'),body]);},handleSave:null,handleSaveApply:null,handleReset:null});