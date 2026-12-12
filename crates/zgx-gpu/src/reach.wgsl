// Corners past the middle, for the corners module (`continuous_source`):
// CSS fits a box's radii to each side (all scaled by one factor where a
// side's two overflow it), not to half the box, so a box 100 by 60 rounded
// 50 on top is a dome. Only boxes whose corners reach past the middle draw
// with this module (`corners_reach`): the quad shader's corners stay as
// they are, and cost what they did.

// A quad's corners fitted as CSS fits them, once a vertex: all scaled by
// one factor, the least of a side's length over its two radii, where a
// side's overflow it.
fn zgx_fitted(v:Vertex)->vec4<f32> {
 if v.options.w<0.5 || v.options.z>0.5 {return v.border;}
 let r=max(v.border,vec4(0.)); let s=v.fade.zw;
 return r*min(min(min(s.x/max(r.x+r.y,1e-6),s.x/max(r.w+r.z,1e-6)),min(s.y/max(r.x+r.w,1e-6),s.y/max(r.y+r.z,1e-6))),1.);
}
// Whether a corner of `r` (top-left, top-right, bottom-right, bottom-left)
// reaches past the middle of a box half `half`.
fn zgx_reaches(r:vec4<f32>, half:vec2<f32>)->bool {return max(max(r.x,r.y),max(r.z,r.w))>min(half.x,half.y);}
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
