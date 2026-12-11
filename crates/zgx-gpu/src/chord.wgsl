// A rounded ring's outer corner as Chrome's raster draws it: not the circle
// but the lines Skia's edge builder makes of it, a little inside it, filled
// with its analytic coverage. `continuous_source` puts `zgx_chord` in
// draw.wgsl's ring for a ring that asks (`mask.y` below zero: an unblurred
// box shadow's, lib.rs's `chrome_shadow`).

// A pixel's share of the half plane `d` device pixels inside a line of
// unit normal `n` (positive: the pixel's centre outside it): the exact
// area, as Skia's analytic coverage takes it.
fn zgx_half_plane(d:f32, n:vec2<f32>)->f32 {
 let a=abs(n); let big=max(a.x,a.y); let small=min(a.x,a.y);
 if small<1e-4 {return saturate(.5-d);}
 if abs(d)<=(big-small)*.5 {return .5-d/big;}
 let t=max((big+small)*.5-abs(d),0.); let corner=t*t/(2.*big*small);
 return select(1.-corner,corner,d>0.);
}
// A y on Skia's analytic edges' grid: a quarter of a device pixel (SnapY).
fn zgx_quarter(y:f32)->f32 {return floor(y*4.+.5)*.25;}
// How far the pixel centred at `at` lies outside the line `a` to `b` (the
// corner's `centre` inside it), and the line's outward normal.
fn zgx_off(at:vec2<f32>, a:vec2<f32>, b:vec2<f32>, centre:vec2<f32>)->vec3<f32> {
 let along=b-a; var n=normalize(vec2(along.y,-along.x));
 if dot(n,a+b-2.*centre)<0. {n=-n;}
 return vec3(dot(at-a,n),n);
}
// The coverage of the device pixel centred at `at` by a corner of `radius`
// device pixels about `centre` (device pixels), toward `toward` (each way
// -1 or 1), `q` from its centre toward its corner. Its quarter circle, a
// conic, is 2^n quads (SkConic::computeQuadPOW2, to a quarter of a device
// pixel), each 2^shift lines (SkQuadraticEdge: from its distance off its
// chord, in 64ths of a quarter pixel), stepped down the screen as
// SkAnalyticQuadraticEdge steps them: its ends on a quarter pixel, each
// step moved as its first end was, then on a whole pixel where it falls
// two or more (along its line from the last), else on a quarter. The
// pixel's distance is the farthest of its quad's lines.
fn zgx_chord(at:vec2<f32>, q:vec2<f32>, centre:vec2<f32>, toward:vec2<f32>, radius:f32)->f32 {
 var error=.06066017*radius; var count=1.;
 for (var i=0; i<4; i++) {if error<=.25 {break;} error*=.25; count*=2.;}
 let arc=1.5707964/count; let middle=arc*.5;
 let first=clamp(floor(atan2(q.y,q.x)/arc),0.,count-1.)*arc;
 var p0=centre+radius*toward*vec2(cos(first),sin(first));
 var p2=centre+radius*toward*vec2(cos(first+arc),sin(first+arc));
 let p1=centre+radius/cos(middle)*toward*vec2(cos(first+middle),sin(first+middle));
 let off=floor(abs(p1*2.-p0-p2)*64.);
 let far=floor((max(off.x,off.y)+floor(min(off.x,off.y)*.5)+16.)/32.);
 let shift=clamp(select(0u,(firstLeadingBit(u32(far))+1u)>>1u,far>0.),1u,6u);
 let lines=1u<<shift;
 // Down the screen.
 if p0.y>p2.y {let top=p2; p2=p0; p0=top;}
 let last=zgx_quarter(p2.y); let moved=zgx_quarter(p0.y)-p0.y;
 var start=vec2(p0.x,p0.y+moved); var before=p0;
 var best=vec3(-1e9,1.,0.);
 // (Up to 64 lines, as SkQuadraticEdge's MAX_COEFF_SHIFT allows: a
 // constant bound FXC unrolls or loops as it likes.)
 for (var k=1u; k<=64u; k++) {
  if k>lines {break;}
  var to=vec2(p2.x,last);
  if k<lines {
   let t=f32(k)/f32(lines);
   let curve=(1.-t)*(1.-t)*p0+2.*t*(1.-t)*p1+t*t*p2;
   let fall=curve-before; before=curve;
   let raw=vec2(curve.x,curve.y+moved);
   to=vec2(raw.x,min(last,zgx_quarter(raw.y)));
   if abs(fall.y)>=2.&&abs(fall.y)*64.>abs(fall.x) {
    let y=min(last,floor(raw.y+.5));
    to=vec2(raw.x-(raw.x-start.x)/(raw.y-start.y)*(raw.y-y),y);
   }
  }
  let d=zgx_off(at,start,to,centre);
  if d.x>best.x {best=d;}
  start=to;
 }
 return zgx_half_plane(best.x,best.yz);
}
