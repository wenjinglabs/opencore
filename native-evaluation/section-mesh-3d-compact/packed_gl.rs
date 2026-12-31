// SPDX-License-Identifier: Apache-2.0
//! Bounded single-section upload, exact compact per-vertex or per-face
//! instanced shaders. No new cache or global f32 positions.
include!("gl_common.rs");
use crate::{owner::PayloadOwner,mesh3::{self,Anchor,Palette,Packed,CORNER_WORDS,MAX_SECTION_VERTICES},diagnostic::Work};
const UNSIGNED_BYTE:u32=0x1401;
unsafe extern "C"{
 fn eglGetCurrentContext()->*mut c_void;fn eglGetCurrentDisplay()->*mut c_void;
 fn glVertexAttribIPointer(index:u32,size:i32,kind:u32,stride:i32,pointer:*const c_void);
 fn glVertexAttribDivisor(index:u32,divisor:u32);
 fn glUniform3fv(location:i32,count:i32,value:*const f32);
 fn glDrawArraysInstanced(mode:u32,first:i32,count:i32,instances:i32);
}
type EglOwner=(*mut c_void,*mut c_void);
fn owner()->Option<EglOwner>{let(d,c)=unsafe{(eglGetCurrentDisplay(),eglGetCurrentContext())};if d.is_null()||c.is_null(){None}else{Some((d,c))}}
const SHADER_HEAD:&str=r#"#version 300 es
precision highp float;
precision highp int;
layout(location=0) in highp uvec4 a_packed;
uniform mat4 u_view_projection;
uniform vec3 u_section_offset;
uniform highp vec3 u_colors[48];
out mediump vec3 v_color;
void main() {
    highp uvec3 pos = a_packed.xyz;
"#;
const SHADER_TAIL:&str=r#"    gl_Position = u_view_projection * vec4(vec3(pos) + u_section_offset, 1.0);
    v_color = u_colors[int(a_packed.w)];
}
"#;
fn packed_program<const FACE:bool>()->Result<u32,&'static str>{
 let mut src=String::from(SHADER_HEAD);
 if FACE{
  use std::fmt::Write;
  write!(&mut src,"    const uint words[6] = uint[6]({}u,{}u,{}u,{}u,{}u,{}u);\n",CORNER_WORDS[0],CORNER_WORDS[1],CORNER_WORDS[2],CORNER_WORDS[3],CORNER_WORDS[4],CORNER_WORDS[5]).unwrap();
  src.push_str("    uint bits = words[a_packed.w % 6u] >> (3u * uint(gl_VertexID));\n    pos += uvec3(bits & 1u, (bits >> 1u) & 1u, (bits >> 2u) & 1u);\n");
 }
 src.push_str(SHADER_TAIL);let vs=compile(VERTEX_SHADER,src.as_bytes())?;
 let fs=match compile(FRAGMENT_SHADER,FRAGMENT_SOURCE){Ok(s)=>s,Err(e)=>{unsafe{glDeleteShader(vs)};return Err(e)}};
 let p=unsafe{glCreateProgram()};let mut status=0;
 unsafe{if p!=0{glAttachShader(p,vs);glAttachShader(p,fs);glLinkProgram(p);glGetProgramiv(p,LINK_STATUS,&mut status);}glDeleteShader(vs);glDeleteShader(fs);}
 if p==0||status!=1||check_gl("link GL error").is_err(){if p!=0{unsafe{glDeleteProgram(p)}}return Err("packed ES3 shader link failed")}Ok(p)
}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]pub struct Memory{
 pub scratch_backing:usize,pub logical_vbo:usize,pub max_old_plus_incoming_upload:usize,pub uniform_source_bytes:usize,
}
pub struct PackedDiagnostic<const FACE:bool>{
 p:u32,vao:u32,vbo:u32,matrix:i32,offset:i32,context:EglOwner,policy:[u8;32],
 max_sections:usize,limit:usize,max_width:i32,max_height:i32,scratch:Vec<Packed>,
 logical_vbo:usize,max_old_plus_incoming:usize,_thread:std::marker::PhantomData<std::rc::Rc<()>>,
}
impl<const FACE:bool>PackedDiagnostic<FACE>{
 pub fn new(palette:&Palette,max_sections:usize,limit:usize)->Result<Self,&'static str>{
  if max_sections==0||max_sections>392||limit<6||limit>MAX_SECTION_VERTICES||size_of::<Packed>()!=4{return Err("bound")}
  let context=owner().ok_or("no current EGL")?;let mut major=0;unsafe{glGetIntegerv(MAJOR_VERSION,&mut major)};check_gl("ES3")?;if major<3{return Err("requires GLES3")}
  let mut max=[0;2];unsafe{glGetIntegerv(MAX_VIEWPORT_DIMS,max.as_mut_ptr())};check_gl("viewport limit")?;if max[0]<1||max[1]<1{return Err("viewport limit")}
  let p=packed_program::<FACE>()?;let matrix=unsafe{glGetUniformLocation(p,b"u_view_projection\0".as_ptr().cast())};let offset=unsafe{glGetUniformLocation(p,b"u_section_offset\0".as_ptr().cast())};let colors=unsafe{glGetUniformLocation(p,b"u_colors[0]\0".as_ptr().cast())};
  if matrix<0||offset<0||colors<0||check_gl("uniforms").is_err(){unsafe{glDeleteProgram(p)};return Err("uniforms")}
  let mut d=Self{p,vao:0,vbo:0,matrix,offset,context,policy:palette.fingerprint(),max_sections,limit,max_width:max[0].min(8192),max_height:max[1].min(8192),scratch:Vec::new(),logical_vbo:0,max_old_plus_incoming:0,_thread:std::marker::PhantomData};
  unsafe{
   glUseProgram(p);glUniform3fv(colors,48,palette.exact_colors().as_ptr().cast());
   glGenVertexArrays(1,&mut d.vao);glGenBuffers(1,&mut d.vbo);
   if d.vao!=0&&d.vbo!=0{glBindVertexArray(d.vao);glBindBuffer(ARRAY_BUFFER,d.vbo);glEnableVertexAttribArray(0);glVertexAttribIPointer(0,4,UNSIGNED_BYTE,4,ptr::null());glVertexAttribDivisor(0,u32::from(FACE));glBindVertexArray(0);glBindBuffer(ARRAY_BUFFER,0);}
  }
  if d.vao==0||d.vbo==0||check_gl("packed buffer").is_err(){let _=d.destroy();return Err("packed buffer")}Ok(d)
 }
 pub fn memory(&self)->Memory{Memory{scratch_backing:self.scratch.capacity()*4,logical_vbo:self.logical_vbo,max_old_plus_incoming_upload:self.max_old_plus_incoming,uniform_source_bytes:48*3*4}}
 pub fn draw(&mut self,o:&PayloadOwner<'_>,p:&Palette,a:&Anchor,m:&[f32;16],width:i32,height:i32)->Result<Work,&'static str>{
  if owner()!=Some(self.context)||self.p==0{return Err("wrong context")}
  if width<=0||height<=0||width>self.max_width||height>self.max_height||!m.iter().all(|x|x.is_finite()){return Err("invalid view")}
  let frame=o.frame();if !a.matches(frame)||o.registry().fingerprint()!=p.fingerprint()||self.policy!=p.fingerprint(){return Err("anchor or policy")}
  let count=frame.keys().count();if count==0||count>self.max_sections{return Err("section bound")}
  unsafe{
   glViewport(0,0,width,height);glDisable(BLEND);glDisable(SCISSOR_TEST);glDisable(STENCIL_TEST);glEnable(DEPTH_TEST);glDepthFunc(LESS);glDepthMask(1);glColorMask(1,1,1,1);glEnable(CULL_FACE);glCullFace(BACK);glFrontFace(CCW);glClearColor(0.43,0.67,0.90,1.0);glClearDepthf(1.0);glClear(COLOR_BUFFER_BIT|DEPTH_BUFFER_BIT);glUseProgram(self.p);glUniformMatrix4fv(self.matrix,1,0,m.as_ptr());glBindVertexArray(self.vao);
  }
  let mut work=Work::default();
  for k in frame.keys(){
   let sig=mesh3::signature(o,p,k).map_err(|_|"signature")?;
   let st=mesh3::build_packed::<FACE>(o,p,&sig,&mut self.scratch,self.limit).map_err(|_|"mesh")?;
   work.stats.add(st).map_err(|_|"stats bound")?;work.sections+=1;if self.scratch.is_empty(){continue}
   let bytes=self.scratch.len().checked_mul(4).ok_or("byte overflow")?;let off=a.offset(k).map_err(|_|"offset")?;
   self.max_old_plus_incoming=self.max_old_plus_incoming.max(self.logical_vbo.checked_add(bytes).ok_or("upload overflow")?);self.logical_vbo=0;
   unsafe{glBindBuffer(ARRAY_BUFFER,self.vbo);glBufferData(ARRAY_BUFFER,isize::try_from(bytes).map_err(|_|"byte limit")?,self.scratch.as_ptr().cast(),STATIC_DRAW);}
   check_gl("upload")?;self.logical_vbo=bytes;
   unsafe{glUniform3f(self.offset,off[0],off[1],off[2]);if FACE{glDrawArraysInstanced(TRIANGLES,0,6,self.scratch.len()as i32);}else{glDrawArrays(TRIANGLES,0,self.scratch.len()as i32);}}
   work.draws+=1;work.upload_bytes=work.upload_bytes.checked_add(bytes).ok_or("upload sum")?;
  }
  if work.draws==0&&self.logical_vbo>0{unsafe{glBindBuffer(ARRAY_BUFFER,self.vbo);glBufferData(ARRAY_BUFFER,0,ptr::null(),STATIC_DRAW);}check_gl("empty clear")?;self.logical_vbo=0;}
  unsafe{glBindVertexArray(0)}check_gl("frame")?;Ok(work)
 }
 pub fn destroy(&mut self)->Result<(),&'static str>{if owner()!=Some(self.context){return Err("wrong context")}
  unsafe{glBindVertexArray(0);glUseProgram(0);if self.vao!=0{glDeleteVertexArrays(1,&self.vao);self.vao=0;}if self.vbo!=0{glDeleteBuffers(1,&self.vbo);self.vbo=0;}if self.p!=0{glDeleteProgram(self.p);self.p=0;}}
  self.scratch=Vec::new();self.logical_vbo=0;check_gl("destroy")
 }
}
