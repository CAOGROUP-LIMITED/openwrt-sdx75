'use strict';
'require view';
'require form';
// Dedicated UCI profile; never change network or trigger dialing.
return view.extend({render(){
 const t=(a,b)=>(document.documentElement.lang||navigator.language).toLowerCase().startsWith('zh')?a:b;
 const m=new form.Map('fm190','FM190W-GL · APN',t('离线配置：仅保存参数，不拨号，不修改 WAN。','Offline profile only. No dialing or WAN changes.'));
 const s=m.section(form.NamedSection,'wan','profile',t('蜂窝连接','Cellular connection'));
 const apn=s.option(form.Value,'apn','APN');apn.placeholder=t('留空使用运营商默认值','Empty for carrier default');apn.rmempty=true;
 apn.validate=(_,v)=>!v||(v.length<=150&&v.split('.').every(x=>x.length>0&&x.length<=63&&!/[^A-Za-z0-9-]/.test(x)&&!x.startsWith('-')&&!x.endsWith('-')))||t('APN 格式错误','Invalid APN');
 const family=s.option(form.ListValue,'family',t('地址类型','IP family'));family.value('dual','IPv4 / IPv6');family.value('ipv4','IPv4');family.value('ipv6','IPv6');family.default='dual';family.rmempty=false;
 for(const [key,label] of [['auto',t('自动连接','Auto-connect')],['reconnect',t('断线重连','Reconnect on loss')]]){const opt=s.option(form.Flag,key,label);opt.default='0';opt.rmempty=false;}
 const mode=s.option(form.ListValue,'mode',t('网络模式偏好','Mode preference'));
 for(const [k,v] of [['auto',t('自动','Automatic')],['lte','LTE'],['nr','5G NR'],['lte_nr','LTE + NR']])mode.value(k,v);mode.default='auto';mode.rmempty=false;
 const band=s.option(form.ListValue,'band',t('NR 频段偏好（候选）','Preferred NR band (candidate)'));band.value('auto',t('自动','Automatic'));for(const b of ['n1','n28','n41','n77','n78','n79'])band.value(b,b);band.default='auto';band.rmempty=false;
 band.validate=(id,v)=>mode.formvalue(id)!=='lte'||v==='auto'||t('仅 LTE 时请将 NR 频段设为自动','Choose automatic NR band in LTE mode');
 const dep=s.option(form.ListValue,'deployment',t('组网偏好（仅保存）','Deployment preference (stored only)'));
 for(const [k,v] of [['auto',t('自动','Automatic')],['sa','5G SA'],['nsa','5G NSA']])dep.value(k,v);
 dep.default='auto';dep.rmempty=false;
 dep.validate=(id,v)=>v==='auto'||(mode.formvalue(id)!=='lte'&&!(mode.formvalue(id)==='nr'&&v==='nsa'))||t('组网偏好与网络模式冲突','Incompatible mode and deployment');
 return m.render();}});