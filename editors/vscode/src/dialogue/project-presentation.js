"use strict";

const { webviewDocument, jsonForHtml } = require("../shared/webview");

function projectGraphHtml(webview, project, assets) {
  return webviewDocument(webview, {
    title: "Dialogue Project",
    assets,
    body: `<header class="top"><div><h1>Dialogue Project</h1><p id="summary"></p></div><button id="reload">Reload</button></header>
      <div class="toolbar"><input id="search" type="search" placeholder="Find a file, section or cast" aria-label="Search dialogue project">
      <button id="expand">Expand all</button><button id="collapse">Collapse all</button><button id="fit">Fit</button>
      <button id="zoom-out" aria-label="Zoom out">−</button><button id="zoom-in" aria-label="Zoom in">+</button></div>
      <main><section class="map-panel" aria-label="Project conversation graph"><div id="canvas" tabindex="0"><div id="map"></div></div><p id="map-status" role="status"></p></section>
      <aside><div class="aside-heading"><h2>Files and contracts</h2><button id="create">New contract</button></div>
      <div id="files"></div><section id="contracts" aria-live="polite"><p class="muted">Select a dialogue to inspect its shared typed contracts.</p></section></aside></main>`,
    styles: `
      *{box-sizing:border-box} body{margin:0;padding:16px;background:var(--vscode-editor-background);color:var(--vscode-foreground);font:var(--vscode-font-size) var(--vscode-font-family)}
      h1,h2,h3,p{margin:0} h1{font-size:20px;font-weight:650} h2{font-size:14px} h3{font-size:13px} p{line-height:1.5}
      .top,.toolbar,.aside-heading{display:flex;align-items:center;gap:8px;flex-wrap:wrap}.top,.aside-heading{justify-content:space-between}.top p,.muted,#map-status{color:var(--vscode-descriptionForeground)}
      .toolbar{margin:16px 0 12px} button,input{font:inherit;border-radius:5px;border:1px solid var(--vscode-panel-border);background:var(--vscode-input-background);color:var(--vscode-input-foreground);padding:6px 9px}
      button{background:var(--vscode-button-secondaryBackground);color:var(--vscode-button-secondaryForeground);cursor:pointer;white-space:normal} button:hover{background:var(--vscode-button-secondaryHoverBackground)} button:focus-visible,input:focus-visible,#canvas:focus-visible{outline:2px solid var(--vscode-focusBorder);outline-offset:2px}
      input{min-width:160px;flex:1} main{display:grid;grid-template-columns:minmax(0,1fr) minmax(230px,290px);gap:12px}
      .map-panel{min-width:0} #canvas{height:clamp(390px,70vh,850px);border:1px solid var(--vscode-panel-border);border-radius:8px;overflow:hidden}#map{width:100%;height:100%}
      #map-status{font-size:12px;margin-top:7px} aside{border:1px solid var(--vscode-panel-border);border-radius:8px;padding:12px;min-width:0;overflow-wrap:anywhere;max-height:calc(70vh + 36px);overflow:auto}
      #files{display:grid;gap:6px;margin:12px 0} .file-row{display:grid;grid-template-columns:minmax(0,1fr) auto;gap:4px}.file-row button{text-align:left;overflow:hidden;text-overflow:ellipsis}
      .file-row button[aria-current="true"]{border-color:var(--vscode-focusBorder);background:var(--vscode-list-activeSelectionBackground);color:var(--vscode-list-activeSelectionForeground)}
      .section-list{grid-column:1/-1;display:grid;gap:3px;padding-left:12px}.section-list button{background:transparent;color:var(--vscode-textLink-foreground)}
      #contracts{border-top:1px solid var(--vscode-panel-border);padding-top:12px}.contract-group{margin:12px 0;display:grid;gap:5px}.contract-group button{text-align:left}.contract-group ul{padding-left:18px;margin:4px 0}.contract-group li{line-height:1.5}.contract-name{font-weight:600}.file-card,.section-card{height:100%;width:100%;border:1px solid var(--vscode-panel-border);border-radius:8px;background:var(--vscode-editorWidget-background);padding:10px;display:grid;align-content:center;gap:5px;overflow:hidden}
      .file-card{background:color-mix(in srgb,var(--vscode-editorWidget-background) 92%,var(--vscode-focusBorder));border-color:var(--vscode-focusBorder)}
      .file-card strong,.section-card strong{overflow:hidden;text-overflow:ellipsis;white-space:nowrap}.card-meta{font-size:11px;color:var(--vscode-descriptionForeground);overflow:hidden;text-overflow:ellipsis;white-space:nowrap}.section-card p{font-size:12px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}.card-actions{display:flex;gap:5px}.card-actions button{font-size:11px;padding:3px 7px}
      .project-route{fill:none;stroke:var(--vscode-charts-blue,var(--vscode-textLink-foreground));stroke-width:2px}.project-route.local{stroke:var(--vscode-descriptionForeground);stroke-width:1.4px}
      .route-label{position:absolute;border-radius:9px;font-size:10px;padding:2px 5px;background:var(--vscode-editorWidget-background);border-color:var(--vscode-charts-blue,var(--vscode-focusBorder))}
      .error{color:var(--vscode-errorForeground)}.warning{color:var(--vscode-editorWarning-foreground,var(--vscode-descriptionForeground))}@media(max-width:840px){main{grid-template-columns:minmax(0,1fr)}#canvas{height:clamp(340px,56vh,650px)}aside{max-height:none}}
    `,
    script: `const project = ${jsonForHtml(project)}; (${initializeProjectGraph.toString()})(project,vscode);`,
  });
}

function initializeProjectGraph(project, vscode) {
  const $ = id => document.getElementById(id);
  const files = project.documents || [];
  const state = vscode.getState()?.dialogueProject || {};
  const expanded = new Set((state.root === project.root ? state.expanded : []) || []);
  let selected = state.root === project.root ? state.selected : undefined;
  let query = state.root === project.root ? state.query || "" : "";
  const save = () => vscode.setState({ dialogueProject: { root:project.root, expanded:[...expanded],selected,query } });
  $("search").value = query;
  const graph = window.tuaMountPreviewGraph($("map"), { viewport:{ x:0,y:0,zoom:1 },onViewportChange(){} });
  const element = (tag, text, className) => {
    const node = document.createElement(tag);
    if (text !== undefined) node.textContent = text;
    if (className) node.className = className;
    return node;
  };
  const button = (text, action) => {
    const control = element("button",text,"nodrag nopan");
    control.type = "button"; control.addEventListener("click",action); return control;
  };
  const open = (file, range) => vscode.postMessage({ command:"open",uri:file.uri,range });
  const matched = file => {
    const filter = query.trim().toLowerCase();
    return !filter || [file.path,file.documentId,...file.sections.flatMap(section=>[section.label,section.excerpt]),...file.imports.map(item=>item.module)]
      .some(value=>String(value || "").toLowerCase().includes(filter));
  };
  const toggle = file => {
    if (expanded.has(file.uri)) expanded.delete(file.uri); else expanded.add(file.uri);
    save(); render(); graph.fit();
  };
  function select(file) {
    selected = file.uri;
    save();
    renderList();
    $("contracts").replaceChildren(element("p","Loading typed contracts…","muted"));
    if (file.error) {
      $("contracts").replaceChildren(element("p",file.error,"error"));
      return;
    }
    vscode.postMessage({command:"contracts",uri:file.uri});
  }
  function renderList() {
    $("files").replaceChildren(...files.filter(matched).map(file => {
      const row=element("div",undefined,"file-row");
      const name=button(file.path,()=>select(file));name.setAttribute("aria-current",String(file.uri===selected));
      name.title=file.documentId || file.path;row.append(name,button(expanded.has(file.uri)?"−":"+",()=>toggle(file)));
      if (expanded.has(file.uri)) {
        const list=element("div",undefined,"section-list");
        for (const section of file.sections) list.append(button(section.label,()=>open(file,section.range)));
        row.append(list);
      }
      return row;
    }));
  }
  function card(file, section) {
    const root=element("div",undefined,section?"section-card":"file-card");
    root.append(element("strong",section?section.label:file.documentId||file.path));
    root.append(element("span",section?(section.entry?"Public entry · ":"")+(section.unreachable?"Unreachable · ":"")+section.kind:file.path,section?.unreachable?"card-meta warning":"card-meta"));
    if (section) root.append(element("p",section.excerpt || ""));
    else root.append(element("span",file.error?"Source needs attention":(file.sectionCount||0)+" sections · "+(file.routeCount||0)+" routes",file.error?"error":"card-meta"));
    const actions=element("div",undefined,"card-actions");
    actions.append(button("Source",()=>open(file,section?.range)));
    if (!section) actions.append(button(expanded.has(file.uri)?"Collapse":"Expand",()=>toggle(file)),button("Contracts",()=>select(file)));
    root.append(actions);return root;
  }
  function render() {
    const shown=files.filter(matched);
    const nodes=[],byFile=new Map(),bySection=new Map(),edges=[];
    const width=248, spacing=370, header=104, sectionHeight=108;
    for (const [column,file] of shown.entries()) {
      const x=column*spacing,y=0;
      const group={id:"file-"+column,type:"card",position:{x,y},width,height:header,data:{element:card(file)}};
      const isExpanded=expanded.has(file.uri);
      byFile.set(file.uri,group);
      if (isExpanded && file.sections.length) {
        nodes.push({id:"group-"+column,type:"dialogueGroup",position:{x:x-12,y:-12},width:width+24,
          height:header+24+file.sections.length*(sectionHeight+18),draggable:false,selectable:false,zIndex:-1,data:{label:""}});
      }
      nodes.push(group);
      if (!isExpanded) continue;
      for (const [index,section] of file.sections.entries()) {
        const node={id:"section-"+column+"-"+index,type:"card",position:{x,y:header+18+index*(sectionHeight+18)},width,height:sectionHeight,data:{element:card(file,section)}};
        bySection.set(file.uri+"#"+section.label,node);nodes.push(node);
      }
    }
    const grouped=new Map();
    for (const file of shown) for (const route of file.routes) {
      const source=bySection.get(file.uri+"#"+file.sections[route.section]?.label)||byFile.get(file.uri);
      const target=bySection.get(route.targetUri+"#"+route.targetLabel)||byFile.get(route.targetUri);
      if (!source||!target||source===target&&route.targetUri===file.uri&&!expanded.has(file.uri)) continue;
      const key=source.id+"→"+target.id;
      const entry=grouped.get(key)||{source,target,routes:[],local:file.uri===route.targetUri};
      entry.routes.push({file,route});grouped.set(key,entry);
    }
    let index=0;
    for (const {source,target,routes,local} of grouped.values()) {
      if (index>=2048) break;
      const lane=20+(index%9)*7;
      const sx=source.position.x+width,sy=source.position.y+source.height/2,ty=target.position.y+target.height/2;
      const tx=local?target.position.x+width:target.position.x;
      const top=-65-(index%12)*15;
      const path=local
        ? "M "+sx+" "+sy+" H "+(sx+lane)+" V "+(source===target?ty+24:ty)+" H "+tx
        : "M "+sx+" "+sy+" H "+(sx+lane)+" V "+top+" H "+(tx-lane)+" V "+ty+" H "+tx;
      const first=routes[0];
      const title=routes.map(({file,route})=>file.sections[route.section]?.label+" → "+route.target).join("\n");
      edges.push({id:"route-"+index++,type:"preview",source:source.id,target:target.id,markerEnd:{...graph.arrow,color:local?"var(--vscode-descriptionForeground)":"var(--vscode-charts-blue,var(--vscode-textLink-foreground))"},
        data:{path,className:"project-route"+(local?" local":""),title,onClick:()=>open(first.file,first.route.range),
          label:{className:"route-label",text:String(routes.length),title,x:sx+lane,y:local?(sy+ty)/2:top}}});
    }
    const bottom=Math.max(header,...nodes.map(node=>node.position.y+node.height));
    const right=Math.max(width,...nodes.map(node=>node.position.x+node.width));
    const top=edges.some(edge=>!edge.data.className.includes("local"))?-255:-28;
    graph.update(nodes,edges,{x:-100,y:top-10,width:right+200,height:bottom-top+34});
    const invalid=shown.filter(file=>file.error).length,unresolved=shown.flatMap(file=>file.routes).filter(route=>route.error).length;
    const unreachable=shown.flatMap(file=>file.sections).filter(section=>section.unreachable).length;
    const omittedSections=shown.reduce((sum,file)=>sum+Math.max(0,(file.sectionCount||0)-file.sections.length),0);
    const omittedRoutes=shown.reduce((sum,file)=>sum+Math.max(0,(file.routeCount||0)-file.routes.length),0);
    $("summary").textContent=files.length+" files · "+files.reduce((sum,file)=>sum+(file.sectionCount||0),0)+" sections";
    $("map-status").textContent=shown.length+" files shown · "+edges.length+" connections"+(invalid?" · "+invalid+" invalid files":"")+(unresolved?" · "+unresolved+" unresolved routes":"")+(unreachable?" · "+unreachable+" unreachable sections":"")+(project.omitted?" · "+project.omitted+" additional files omitted":"")+(omittedSections||omittedRoutes?" · "+omittedSections+" sections and "+omittedRoutes+" routes omitted":"")+(grouped.size>edges.length?" · additional connections omitted":"");
    renderList();
  }
  function showContracts(message) {
    if(message.uri!==selected)return;
    const box=$("contracts");box.replaceChildren();
    if(message.error){box.append(element("p",message.error,"error"));return}
    const data=message.data, file=files.find(file=>file.uri===selected);
    box.append(element("h3",file.documentId||file.path));
    const routes=element("section",undefined,"contract-group");
    routes.append(element("h3","Routes"));
    for(const route of file.routes) {
      const label=(file.sections[route.section]?.label||"Section")+" → "+route.target;
      const control=button(label,()=>open(file,route.range));
      if(route.error){control.classList.add("error");control.title=route.error;}
      routes.append(control);
    }
    if (!file.routes.length) routes.append(element("p","No authored routes","muted"));
    box.append(routes);
    const groups=[["Characters",Object.entries(data.characters||{}).flatMap(([alias,cast])=>Object.entries(cast).map(([name,value])=>alias+"."+name+" · "+(value.name||value.type)))],
      ["Context",data.contracts.contextFields.map(field=>field.path+" · "+field.type)],
      ["Actions",Object.entries(data.contracts.actions).map(([name,value])=>name+" · "+value.type)],
      ["Events",Object.entries(data.contracts.events).map(([name,value])=>name+" · "+value.type)]];
    for(const [title,items] of groups){
      const group=element("section",undefined,"contract-group");group.append(element("h3",title));
      const imports=file.imports.filter(item=>title==="Characters"?!item.alias.startsWith("__"):item.alias==="__"+title.toLowerCase());
      for(const item of imports)group.append(button(item.module,()=>vscode.postMessage({command:"openContract",alias:item.alias,uri:file.uri})));
      if(items.length){const list=element("ul");for(const item of items)list.append(element("li",item));group.append(list)}
      else group.append(element("p","None declared","muted"));
      box.append(group);
    }
  }
  $("search").addEventListener("input",()=>{query=$("search").value;save();render();graph.fit()});
  $("expand").addEventListener("click",()=>{for(const file of files.filter(matched))expanded.add(file.uri);save();render();graph.fit()});
  $("collapse").addEventListener("click",()=>{expanded.clear();save();render();graph.fit()});
  $("reload").addEventListener("click",()=>vscode.postMessage({command:"reload"}));
  $("create").addEventListener("click",()=>vscode.postMessage({command:"create"}));
  $("fit").addEventListener("click",()=>graph.fit());
  $("zoom-in").addEventListener("click",()=>graph.zoom(graph.scale()*1.25));
  $("zoom-out").addEventListener("click",()=>graph.zoom(graph.scale()/1.25));
  window.addEventListener("message",event=>{if(event.data.command==="contracts")showContracts(event.data)});
  render();graph.fit();
  const prior=files.find(file=>file.uri===selected);
  if(prior)select(prior);
}

module.exports = { projectGraphHtml };
