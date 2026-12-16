struct Rect {
  pos: vec2<f32>,
  size: vec2<f32>,
  color: vec4<f32>,
};

@group(0) @binding(0) var<uniform> globals: Globals;
struct Globals {
  resolution: vec2<f32>,
  scale: f32,
  _pad0: f32,
  scroll: vec2<f32>,
  _pad1: vec2<f32>,
};

struct VertexInput {
  @builtin(vertex_index) vi: u32,
};

struct InstanceInput {
  @location(0) pos: vec2<f32>,
  @location(1) size: vec2<f32>,
  @location(2) color: vec4<f32>,
};

struct VertexOutput {
  @builtin(position) clip: vec4<f32>,
  @location(0) color: vec4<f32>,
};

@vertex
fn vs_main(v: VertexInput, inst: InstanceInput) -> VertexOutput {
  var corners = array<vec2<f32>, 4>(
    vec2(0.0, 0.0), vec2(1.0, 0.0), vec2(1.0, 1.0), vec2(0.0, 1.0)
  );
  let local = corners[v.vi % 4u] * inst.size;
  let doc = inst.pos + local - globals.scroll;
  let phys = doc * globals.scale;
  let ndc = vec2(
    phys.x / globals.resolution.x * 2.0 - 1.0,
    1.0 - phys.y / globals.resolution.y * 2.0,
  );
  var out: VertexOutput;
  out.clip = vec4(ndc, 0.0, 1.0);
  out.color = inst.color;
  return out;
};

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
  return in.color;
}
