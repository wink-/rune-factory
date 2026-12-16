export const columns = [
  {field:"id", title:"Shipment", width:128},
  {field:"customer", title:"Customer", width:238},
  {field:"destination", title:"Destination", width:228},
  {field:"service", title:"Service", width:134},
  {field:"status", title:"Status", width:152},
  {field:"units", title:"Units", type:"number", editable:true, width:108},
  {field:"freight", title:"Freight", type:"number", width:124}
];

const customers = ["Aster Office","Fjord Supply","Linden & Co.","Nori Works","Studio Nine",
  "Arc Press","Tempo Retail","Bluebird Co.","Alder Audio","Terra Goods"];
const cities = ["Boston","Montréal","Seattle","Austin","Chicago","Denver","San Diego","Portland","New York"];
const services = ["Ground","Air","Express","Ground"];
const status = ["In transit","Delivered","Processing","On hold","Dispatched"];

export function manifest(n) {
  return Array.from({length:n},(_,i) => ({
    id:"SH-"+String(i).padStart(6,"0"),
    customer:customers[i%customers.length],
    destination:cities[(i*7+Math.floor(i/11))%cities.length],
    service:services[(i+Math.floor(i/7))%services.length],
    status:status[(i+Math.floor(i/9))%status.length],
    units:1+(i*7919)%n,
    freight:30+(i*463)%5000
  }));
}
