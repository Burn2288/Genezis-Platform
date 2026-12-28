function chart(mode){
 const series={admin:[1146,1181,1165,1214,1200,1265,1284],new:[4,7,5,9,6,8,8],net:[3,5,2,8,4,6,4],negative:[-2,1,-4,2,-3,1,-3],active:[112,159,141,185,156,208,193]}
 const data=mode==='flow'?[series.new,[1,2,3,1,2,2,4]]:[series[mode]||series.new],a=data.flat(),min=mode==='admin'?1100:Math.min(0,...a),max=Math.max(...a),h=mode==='admin'?64:84,w=304
 const x=i=>14+i*46,y=n=>Math.round(7+(max-n)/(max-min)*(h-29))
 const colors=['var(--accent)','#ffa88d']
 return '<svg class="trend52" style="width:100%;display:block;height:'+h+'px" viewBox="0 0 304 '+h+'" preserveAspectRatio="none" role="img" aria-label="'+(mode==='active'?'Уникальные участники по дням, за неделю без повторов':mode==='admin'?'Активные за последние семь дней на дату':'По дням')+': '+data.map(d=>d.join(', ')).join(' / ')+'"><defs><linearGradient id="wash" x2="0" y2="1"><stop stop-color="var(--accent)" stop-opacity=".29"/><stop offset="1" stop-color="var(--accent)" stop-opacity=".01"/></linearGradient></defs>'+
 [7,y(min),y((min+max)/2)].map(py=>'<path stroke="currentColor" opacity=".10" stroke-dasharray="3 4" d="M8 '+py+'H296"/>').join('')+
 (min<0?'<path stroke="currentColor" opacity=".6" d="M0 '+y(0)+'H304"/><text y="'+(y(0)-2)+'" font-size="10" fill="currentColor">0</text>':'')+
 data.map((d,j)=>{let line='M'+x(0)+' '+y(d[0])+d.slice(1).map((n,i)=>' C'+(x(i)+21)+' '+y(d[i])+' '+(x(i)+25)+' '+y(n)+' '+x(i+1)+' '+y(n)).join('')
 return (j||min<0?'':'<path fill="url(#wash)" d="'+line+'V'+y(min)+'H14Z"/>')+'<path fill="none" stroke="'+colors[j]+'" stroke-width="2.3" d="'+line+'"/>'+d.map((n,i)=>'<circle cx="'+x(i)+'" cy="'+y(n)+'" r="'+(i===6?3.7:2.4)+'" fill="'+colors[j]+'"><title>'+n+'</title></circle>').join('')}).join('')+
 ['Пн','Вт','Ср','Чт','Пт','Сб','Вс'].map((t,i)=>'<text x="'+x(i)+'" y="'+(h-3)+'" text-anchor="middle" font-size="12" fill="var(--muted)">'+t+'</text>').join('')+'</svg>'
}
