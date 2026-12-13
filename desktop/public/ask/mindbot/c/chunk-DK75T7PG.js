var o={v:" ",a:" ",r:" ",syn:`
`,fam:`
`},g=!1,d=new Map;async function h(){if(!g){g=!0;try{let n=(await import("./lexicon-6JV7EYRX.js")).default;o={v:` ${n.v} `,a:` ${n.a} `,r:` ${n.r} `,syn:typeof n.syn=="string"?n.syn:`
`,fam:typeof n.fam=="string"?n.fam:`
`}}catch{}}}var l=(n,t)=>n.includes(` ${t} `),O=n=>l(o.v,n),v=n=>l(o.a,n),L=n=>l(o.r,n),y=()=>g&&o.syn.length>1;function x(n,t,s){for(let e=n.indexOf(t);e>=0;e=n.indexOf(t,e+1)){let r=n.charCodeAt(e-1),i=n.charCodeAt(e+t.length);!(r===32||r===58||r===10)||!(i===32||i===10)||s(n.lastIndexOf(`
`,e)+1,e)}}var a=new Map;function m(n){let t=a.get(n);if(!t){let s=new Set,e=o.fam;x(e,n,(r,i)=>{let c=e.indexOf(" ",r),f=e.indexOf(`
`,i);if(i===r)for(let p of e.slice(c+1,f).split(" "))s.add(p);else s.add(e.slice(r,c))}),t=[...s],a.size>4e3&&a.clear(),a.set(n,t)}return t}function u(n){let t=d.get(n);if(!t){let s=[];x(o.syn,n,e=>{s[s.length-1]!==e&&s.push(e)}),t=s,d.size>4e3&&d.clear(),d.set(n,t)}return t}function W(n){if(!y())return[];let t=new Set(m(n)),s=o.syn,e=u(n);for(let r of e){let i=s.indexOf(`
`,r),c=s.slice(s.indexOf(":",r)+1,i<0?void 0:i).split(" ");for(let f of c)f!==n&&!f.includes("_")&&(e.length===1||u(f).length===1)&&t.add(f)}return t.delete(n),[...t]}export{h as a,O as b,v as c,L as d,y as e,m as f,u as g,W as h};
