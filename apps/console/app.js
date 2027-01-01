const $=id=>document.getElementById(id);
let requestId=0;
async function rpc(url,method,params=[]){
 const response=await fetch(url,{method:"POST",headers:{"Content-Type":"application/json"},body:JSON.stringify({jsonrpc:"2.0",id:++requestId,method,params})});
 if(!response.ok)throw new Error("RPC HTTP "+response.status);
 const data=await response.json();
 if(data.error)throw new Error(data.error.message||"RPC error");
 if(!Object.prototype.hasOwnProperty.call(data,"result"))throw new Error("Invalid JSON-RPC response");
 return data.result;
}
function setOffline(message){
 $("dot").className="dot offline";$("connectionText").textContent="Not connected";
 $("connectionDetail").textContent=message;$("chainId").textContent="—";$("blockHeight").textContent="—";
 $("clientVersion").textContent="—";$("networkVersion").textContent="—";$("refreshBtn").disabled=true;
}
async function connect(){
 const url=$("rpcUrl").value.trim();$("shownRpc").textContent=url;
 $("connectBtn").disabled=true;$("connectBtn").textContent="Checking…";
 $("connectionText").textContent="Connecting…";
 try{
  const [chain,block,client,network]=await Promise.all([
   rpc(url,"eth_chainId"),rpc(url,"eth_blockNumber"),rpc(url,"web3_clientVersion"),rpc(url,"net_version")
  ]);
  if(typeof chain!=="string"||!/^0x[0-9a-f]+$/i.test(chain))throw new Error("Node returned an invalid chain ID");
  if(typeof block!=="string"||!/^0x[0-9a-f]+$/i.test(block))throw new Error("Node returned an invalid block height");
  $("chainId").textContent=BigInt(chain).toString();$("blockHeight").textContent=BigInt(block).toString();
  $("clientVersion").textContent=String(client);$("networkVersion").textContent=String(network);
  $("dot").className="dot online";$("connectionText").textContent="Connected";
  $("connectionDetail").textContent="Read-only RPC checks passed";$("refreshBtn").disabled=false;
  $("lastChecked").textContent="Checked "+new Date().toLocaleTimeString();
 }catch(error){setOffline(error.message+" — RPC unavailable or CORS blocked");$("lastChecked").textContent="Checked "+new Date().toLocaleTimeString()}
 finally{$("connectBtn").disabled=false;$("connectBtn").textContent="Connect"}
}
$("connectForm").addEventListener("submit",event=>{event.preventDefault();connect()});
$("refreshBtn").addEventListener("click",connect);
setOffline("No live NRM JSON-RPC node is connected yet");
