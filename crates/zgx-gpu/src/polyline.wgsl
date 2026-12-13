// Canvas polyline strokes, appended to draw.wgsl as a module of their own
// (its own pipeline: `shade` and the quads it draws are untouched). A
// quad covers one stroke: `mask.y` is its first point's index plus one in
// `points`, `mask.z` its point count; `border` is its half width, cap
// (0 butt, 1 square, 2 round), join (0 miter, 1 bevel, 2 round) and miter
// limit. Its points run left to right (x never decreasing), so a pixel
// finds the segments within its reach by a binary search, not a walk of
// them all, and shades the stroke's exact shape, antialiased over a device
// pixel as `shade`'s boxes are.
//
// The distance to the line less the half width is the exact signed
// distance to it stroked with round joins and caps: one shape, so its
// depth holds across the segments (pieces measured each alone would meet
// inside it at depth 0, darkening every join). Other joins and caps then
// cut or add near their own point alone.
@group(2) @binding(0) var<storage, read> points:array<vec2<f32>>;

fn zgx_distance(p:vec2<f32>, a:vec2<f32>, b:vec2<f32>)->f32 {
 let pa=p-a; let ba=b-a;
 return length(pa-ba*clamp(dot(pa,ba)/max(dot(ba,ba),1e-12),0.,1.));
}
// `d` with the join at `v` between a segment coming in along `d0` and one
// going out along `d1` mitred or bevelled: round, it is `d` already.
fn zgx_join(d:f32, p:vec2<f32>, v:vec2<f32>, d0:vec2<f32>, d1:vec2<f32>, h:f32, join:f32, limit:f32)->f32 {
 let turn=d0.x*d1.y-d0.y*d1.x;
 if join>1.5 || abs(turn)<1e-6 {return d;}
 // The outside of the turn, where the segments' edges part at `a` and `b`.
 let side=select(1.,-1.,turn>0.);
 let n0=vec2(-d0.y,d0.x)*side; let n1=vec2(-d1.y,d1.x)*side;
 let m=normalize(n0+n1);
 let cos_half=sqrt(max((1.+dot(n0,n1))*.5,0.));
 let q=p-v;
 if join<.5 && cos_half>1e-6 && 1./cos_half<=limit {
  // A miter adds the kite from `v` by `a` to the tip where the edges meet
  // and back by `b`: convex, so inside it the nearest of its sides.
  let a=v+n0*h; let b=v+n1*h; let tip=v+m*(h/cos_half);
  let inside=max(max(dot(q,n0)-h,dot(q,n1)-h),max(-dot(q,d0),dot(q,d1)));
  let kite=select(min(zgx_distance(p,a,tip),zgx_distance(p,tip,b)),inside,inside<=0.);
  return min(d,kite);
 }
 // A bevel cuts the round join's disk beyond the chord from `a` to `b`,
 // and its antialiased edge (a pixel past it): the wedge between the
 // segments' ends, where nothing else lies.
 if dot(q,d0)<0. || dot(q,d1)>0. {return d;}
 return max(d,min(dot(q,m)-h*cos_half,h+1.-length(q)));
}
// `d` with the end at `e`, the stroke leaving it along `out`, butt (the
// round end's half disk cut, and its antialiased edge a pixel past it) or
// square (a box half the width long added).
fn zgx_cap(d:f32, p:vec2<f32>, e:vec2<f32>, out:vec2<f32>, h:f32, cap:f32)->f32 {
 let q=p-e; let along=dot(q,out);
 if cap<.5 {return max(d,min(along,h+1.-length(q)));}
 if cap>1.5 {return d;}
 let box=abs(vec2(along-h*.5,dot(q,vec2(-out.y,out.x))))-vec2(h*.5,h);
 return min(d,length(max(box,vec2(0.)))+min(max(box.x,box.y),0.));
}
// The first index in points[first..first+count] whose x is at least `x`.
fn zgx_seek(first:u32, count:u32, x:f32)->u32 {
 var lo=0u; var hi=count;
 loop {
  if lo>=hi {break;}
  let mid=(lo+hi)/2u;
  if points[first+mid].x<x {lo=mid+1u;} else {hi=mid;}
 }
 return lo;
}
// The signed distance to a box (x, y, width, height) with these corners
// (top-left, top-right, bottom-right, bottom-left).
fn zgx_round_box(p:vec2<f32>, box:vec4<f32>, corners:vec4<f32>)->f32 {
 let q0=p-(box.xy+box.zw*.5);
 let r=select(select(corners.w,corners.z,q0.x>0.),select(corners.x,corners.y,q0.x>0.),q0.y<0.);
 let q=abs(q0)-box.zw*.5+vec2(r);
 return length(max(q,vec2(0.)))+min(max(q.x,q.y),0.)-r;
}
// erf, as draw.wgsl's box shadow works it out.
fn zgx_erf(x:f32)->f32 {
 let x2=x*x;
 return sign(x)*sqrt(1.-exp(-x2*(1.27323954+.147*x2)/(1.+.147*x2)));
}
// What of the span from `lo` to `hi` a Gaussian about `p` covers, `k` one
// over its sigma·√2.
fn zgx_span(p:f32, lo:f32, hi:f32, k:f32)->f32 {
 return .5*(zgx_erf((hi-p)*k)-zgx_erf((lo-p)*k));
}
// What of the rounded `hole`'s band of rows along its top (`top`) or its
// foot, rounded by `corners` (left, right), a Gaussian about `p` covers:
// each row's span across, cut in by the corners' arcs, blurred exactly; the
// rows within three sigmas of `p` sampled, each weighted by the Gaussian,
// evenly round the larger arc (a row's span changes as the square root of
// its distance in from the edge, which evenly spaced rows sample poorly).
fn zgx_band(p:vec2<f32>, hole:vec4<f32>, top:bool, corners:vec2<f32>, k:f32)->f32 {
 let radius=max(corners.x,corners.y);
 if radius<=0. {return 0.;}
 let edge=select(hole.y+hole.w,hole.y,top);
 let reach=2.12132034/k;
 // Those rows, as distances in from the edge.
 let near=clamp(select(edge-p.y-reach,p.y-reach-edge,top),0.,radius);
 let far=clamp(select(edge-p.y+reach,p.y+reach-edge,top),0.,radius);
 if far<=near {return 0.;}
 let first=acos(1.-near/radius); let step=(acos(1.-far/radius)-first)/8.;
 var covered=0.;
 for (var i=0u; i<8u; i++) {
  let angle=first+(f32(i)+.5)*step;
  let in_from_edge=radius*(1.-cos(angle));
  // (None past a corner's own radius: the band is the larger's.)
  let into=max(corners-vec2(in_from_edge),vec2(0.));
  let cut=corners-sqrt(max(corners*corners-into*into,vec2(0.)));
  let t=(select(edge-in_from_edge,edge+in_from_edge,top)-p.y)*k;
  covered+=exp(-t*t)*sin(angle)*zgx_span(p.x,hole.x+cut.x,hole.x+hole.z-cut.y,k);
 }
 return covered*radius*step*k*.56418958;
}
// A blurred inset shadow (`shape.x` 2): over the box `fade`, cut to its
// corners `border`, what the box less itself (moved by the first point,
// shrunk by the second's y) leaves, blurred by the second's x: one less the
// hole blurred, as Chrome blurs its shape. Its rows between the corners
// blur exactly (a square hole's all of them: a product of two spans, so a
// corner's pixel has both sides' shadow); its rounded corners' rows are
// sampled (`zgx_band`). The hole's distance alone gave a pixel near a
// corner only its nearer side's. Sharp ones draw as rings; only these come
// here.
fn zgx_inset(v:Out)->vec4<f32> {
 let p=v.position.xy/viewport.z;
 let first=u32(v.mask.y)-1u;
 let offset=points[first]; let sigma=points[first+1u].x; let spread=points[first+1u].y;
 let hole=vec4(v.fade.xy+offset+vec2(spread),max(v.fade.zw-vec2(spread*2.),vec2(0.)));
 // Top left, top right, bottom right, bottom left; none past the middle.
 let r=min(max(v.border-vec4(spread),vec4(0.)),vec4(min(hole.z,hole.w)*.5));
 let k=1./(max(sigma,1e-4)*1.41421356);
 let a=hole.y+max(r.x,r.y); let b=hole.y+hole.w-max(r.z,r.w);
 var covered=select(0.,zgx_span(p.x,hole.x,hole.x+hole.z,k)*zgx_span(p.y,a,b,k),b>a);
 covered+=zgx_band(p,hole,true,r.xy,k);
 covered+=zgx_band(p,hole,false,r.wz,k);
 let aa=max(1./viewport.z,.5);
 let cover=clamp(.5-zgx_round_box(p,v.fade,v.border)/aa,0.,1.);
 var color=vec4(v.color.rgb*v.color.a,v.color.a)*clamp(1.-covered,0.,1.)*cover;
 if v.mask.x>.5 {color*=region(v.mask.x,v.position.xy);}
 return tinted(v.mask.x,color);
}
fn zgx_polyline(input:Out)->vec4<f32> {
 let v=input;
 if v.shape.x>1.5 {return zgx_inset(v);}
 if v.shape.x>.5 {return zgx_area(v);}
 let p=v.position.xy/viewport.z;
 let first=u32(v.mask.y)-1u; let count=u32(v.mask.z);
 let h=v.border.x; let cap=v.border.y; let join=v.border.z; let limit=v.border.w;
 // Nothing past a miter's tip (or a square cap's corner) reaches further.
 let reach=h*max(limit,1.42)+1.;
 let start=zgx_seek(first,count,p.x-reach);
 let lo=select(start-1u,0u,start==0u);
 // At most 32 segments in reach (the canvas checks its strokes' spacing).
 let hi=min(min(zgx_seek(first,count,p.x+reach+1e-3),count-1u),lo+32u);
 var d=1e9;
 for (var k=lo; k<hi; k++) {
  d=min(d,zgx_distance(p,points[first+k],points[first+k+1u]));
 }
 d-=h;
 if join<1.5 {
  for (var k=max(lo,1u); k<hi; k++) {
   let a=points[first+k-1u]; let b=points[first+k]; let c=points[first+k+1u];
   d=zgx_join(d,p,b,normalize(b-a),normalize(c-b),h,join,limit);
  }
 }
 if cap<1.5 {
  if lo==0u {d=zgx_cap(d,p,points[first],normalize(points[first]-points[first+1u]),h,cap);}
  if hi==count-1u {
   let e=points[first+count-1u];
   d=zgx_cap(d,p,e,normalize(e-points[first+count-2u]),h,cap);
  }
 }
 // Antialiased over a device pixel, as `shade`'s boxes are.
 let aa=max(1./viewport.z,.5);
 var color=v.color;
 color.a*=clamp(.5-d/aa,0.,1.);
 if v.mask.x>.5 {color.a*=region(v.mask.x,v.position.xy);}
 return tinted(v.mask.x,vec4(color.rgb*color.a,color.a));
}
@fragment fn fs_polyline(v:Out)->@location(0) vec4<f32> { return zgx_polyline(v); }
@fragment fn fs_polyline_both(v:Out)->Both { let c=zgx_polyline(v); return Both(c,c); }
