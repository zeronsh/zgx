// Corners past the middle, for the corners module (`continuous_source`):
// CSS fits a box's radii to each side (all scaled by one factor where a
// side's two overflow it), not to half the box, so a box 100 by 60 rounded
// 50 on top is a dome. Only boxes whose corners reach past the middle draw
// with this module (`corners_reach`): the quad shader's corners stay as
// they are, and cost what they did.

// Whether a corner of `r` (top-left, top-right, bottom-right, bottom-left)
// reaches past the middle of a box half `half`.
fn zgx_reaches(r:vec4<f32>, half:vec2<f32>)->bool {return max(max(r.x,r.y),max(r.z,r.w))>min(half.x,half.y);}
// `centred`, signed: positive right of and below the middle.
fn zgx_from_middle(at:vec2<f32>, box:vec4<f32>)->vec2<f32> {
 let middle=round((box.xy+box.zw*0.5)*viewport.z*64.)/64.;
 return (at-middle)/viewport.z;
}
// For such a box `size`, a point `p` from its top-left (`c` from its
// middle): how far toward its corner it is each way (x, y), as `abs(c)` is
// where no corner passes the middle, that corner's radius (z), and whether
// it is a right one (w > 0) and a bottom one (|w| 2). The top row's two
// corners part where neither reaches past the other, and the bottom row's;
// of the two rows' corners the one further out holds, so where two
// opposite corners overlap (a leaf) both cut.
fn zgx_past_middle(r:vec4<f32>, size:vec2<f32>, p:vec2<f32>, c:vec2<f32>)->vec4<f32> {
 let half=size*.5;
 let part=min(max(half.xx,vec2(r.x,r.w)),size.xx-vec2(r.y,r.z));
 let right=vec2(p.x)>part; let toward=c.x*select(vec2(-1.),vec2(1.),right);
 let rt=select(r.x,r.y,right.x); let rb=select(r.w,r.z,right.y);
 let qt=vec2(toward.x,-c.y)-half+vec2(rt); let qb=vec2(toward.y,c.y)-half+vec2(rb);
 let dt=length(max(qt,vec2(0.)))+min(max(qt.x,qt.y),0.)-rt;
 let db=length(max(qb,vec2(0.)))+min(max(qb.x,qb.y),0.)-rb;
 return select(vec4(toward.x,-c.y,rt,select(0.,1.,right.x)),vec4(toward.y,c.y,rb,select(-2.,2.,right.y)),db>dt);
}
