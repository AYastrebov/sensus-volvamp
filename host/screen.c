/* SPDX-License-Identifier: MIT
 * The skin's windows on the screen: small pictures made large by OpenGL ES 2, over what Qt has just drawn and in Qt's own context, so every setting
 * that is changed is put back. After host/screen.c of the Slint Showcase (sensus-slint, MIT). The library is loaded by name: a unit without it gets
 * a line in the log. No function that takes a float by value is called. */
#include "app.h"
#include <ihu/gles2.h>
enum { CURRENT_PROGRAM = 0x8B8D, ARRAY_BUFFER_BINDING = 0x8894, WHICH_TEXTURE = 0x84E0, TEXTURE_BINDING = 0x8069, ATTRIB_ON = 0x8622, BLEND_SRC_RGB = 0x80C9, BLEND_DST_RGB = 0x80C8, BLEND_SRC_A = 0x80CB, BLEND_DST_A = 0x80CA, VIEWS = 2 };

#define GL(X) \
  X(GLuint, glCreateShader, (GLenum)) X(void, glShaderSource, (GLuint, GLsizei, const char *const *, const GLint *)) X(void, glCompileShader, (GLuint)) \
  X(void, glGetShaderiv, (GLuint, GLenum, GLint *)) X(GLuint, glCreateProgram, (void)) X(void, glAttachShader, (GLuint, GLuint)) \
  X(void, glBindAttribLocation, (GLuint, GLuint, const char *)) X(void, glLinkProgram, (GLuint)) X(void, glGetProgramiv, (GLuint, GLenum, GLint *)) \
  X(void, glUseProgram, (GLuint)) X(void, glGenTextures, (GLsizei, GLuint *)) X(void, glBindTexture, (GLenum, GLuint)) X(void, glActiveTexture, (GLenum)) \
  X(void, glTexParameteri, (GLenum, GLenum, GLint)) X(void, glPixelStorei, (GLenum, GLint)) \
  X(void, glTexImage2D, (GLenum, GLint, GLint, GLsizei, GLsizei, GLint, GLenum, GLenum, const void *)) \
  X(void, glTexSubImage2D, (GLenum, GLint, GLint, GLint, GLsizei, GLsizei, GLenum, GLenum, const void *)) \
  X(void, glViewport, (GLint, GLint, GLsizei, GLsizei)) X(void, glGetIntegerv, (GLenum, GLint *)) X(GLboolean, glIsEnabled, (GLenum)) \
  X(void, glEnable, (GLenum)) X(void, glDisable, (GLenum)) X(void, glBindBuffer, (GLenum, GLuint)) X(void, glBlendFunc, (GLenum, GLenum)) \
  X(void, glBlendFuncSeparate, (GLenum, GLenum, GLenum, GLenum)) X(void, glGetVertexAttribiv, (GLuint, GLenum, GLint *)) \
  X(void, glEnableVertexAttribArray, (GLuint)) X(void, glDisableVertexAttribArray, (GLuint)) \
  X(void, glVertexAttribPointer, (GLuint, GLint, GLenum, GLboolean, GLsizei, const void *)) X(void, glDrawArrays, (GLenum, GLint, GLsizei)) X(GLenum, glGetError, (void))
#define X(r, n, a) static r (*p_##n) a;
GL(X)
#undef X

/* picture: new, to be given to OpenGL. It is asked for in on_draw and used there only: its owner may free it right after */
typedef struct { const void *picture; int there, w, h, part[4], place[4]; GLuint texture; int tw, th; } View;
static View view[VIEWS];
static int state;                                         /* 0 to be set up, 1 ready, -1 not possible */
static GLuint program;

int screen_load(void)
{
  HANDLE dll = LoadLibraryW(L"libGLESv2.dll");
  if (!dll) { ihu_log(L"[screen] libGLESv2.dll: error %u", GetLastError()); state = -1; return 0; }
#define X(r, n, a) if (!(*(void **)&p_##n = (void *)GetProcAddressW(dll, L## #n))) { ihu_log(L"[screen] libGLESv2.dll has no " L## #n); state = -1; return 0; }
  GL(X)
#undef X
  return 1;
}

void screen_view(int n, const void *picture, int w, int h, const int *part, const int *place)
{
  View *v = &view[n];
  v->picture = picture; v->there = !!picture;
  if (!picture) return;
  v->w = w; v->h = h;
  for (int i = 0; i < 4; i++) { v->part[i] = part[i]; v->place[i] = place[i]; }
}

void screen_place(int n, const int *place) { for (int i = 0; i < 4; i++) view[n].place[i] = place[i]; }

static GLuint shader(GLenum kind, const char *text)
{
  GLint ok = 0;
  GLuint s = p_glCreateShader(kind);
  p_glShaderSource(s, 1, &text, 0);
  p_glCompileShader(s);
  p_glGetShaderiv(s, GL_COMPILE_STATUS, &ok);
  if (!ok) ihu_log(L"[screen] shader %x does not compile", kind);
  return ok ? s : 0;
}
static int set_up(void)
{
  GLint ok = 0;
  GLuint v = shader(GL_VERTEX_SHADER, "attribute highp vec4 p; varying highp vec2 at; void main() { at = p.zw; gl_Position = vec4(p.xy, 0.0, 1.0); }");
  GLuint f = shader(GL_FRAGMENT_SHADER, "uniform sampler2D t; varying highp vec2 at; void main() { gl_FragColor = texture2D(t, at); }");
  if (!v || !f) return -1;
  program = p_glCreateProgram();
  p_glAttachShader(program, v); p_glAttachShader(program, f);
  p_glBindAttribLocation(program, 0, "p");
  p_glLinkProgram(program);
  p_glGetProgramiv(program, GL_LINK_STATUS, &ok);
  if (!ok) { ihu_log(L"[screen] the program does not link"); return -1; }
  return 1;
}

static void draw(View *v, int high)
{
  if (!v->there || v->w <= 0 || v->h <= 0) return;
  if (!v->texture) p_glGenTextures(1, &v->texture);
  p_glBindTexture(GL_TEXTURE_2D, v->texture);
  if (v->picture && (v->tw != v->w || v->th != v->h)) {
    p_glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR); p_glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
    p_glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE); p_glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
    p_glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA, v->w, v->h, 0, GL_RGBA, GL_UNSIGNED_BYTE, v->picture);
    v->tw = v->w; v->th = v->h;
  } else if (v->picture) p_glTexSubImage2D(GL_TEXTURE_2D, 0, 0, 0, v->w, v->h, GL_RGBA, GL_UNSIGNED_BYTE, v->picture);
  v->picture = 0;
  float l = (float)v->part[0] / (float)v->w, r = (float)(v->part[0] + v->part[2]) / (float)v->w, t = (float)v->part[1] / (float)v->h, b = (float)(v->part[1] + v->part[3]) / (float)v->h;
  const float quad[16] = { -1, 1, l, t,  1, 1, r, t,  -1, -1, l, b,  1, -1, r, b };
  p_glViewport(v->place[0], high - v->place[1] - v->place[3], v->place[2], v->place[3]);     /* OpenGL counts from the bottom */
  p_glVertexAttribPointer(0, 4, GL_FLOAT, 0, 0, quad);
  p_glDrawArrays(GL_TRIANGLE_STRIP, 0, 4);
}

void on_draw(void)
{
  static const GLenum switches[] = { GL_BLEND, GL_DEPTH_TEST, GL_SCISSOR_TEST, GL_CULL_FACE, GL_STENCIL_TEST };
  GLint port[4], was_program, buffer, unit, bound, align, attrib, s1, d1, s2, d2;
  GLboolean on[5];
  int first = !state;
  if (state < 0) return;
  skin_views();
  if (!view[0].there && !view[1].there) return;
  p_glGetIntegerv(GL_VIEWPORT, port); p_glGetIntegerv(CURRENT_PROGRAM, &was_program); p_glGetIntegerv(ARRAY_BUFFER_BINDING, &buffer);
  p_glGetIntegerv(GL_UNPACK_ALIGNMENT, &align); p_glGetIntegerv(WHICH_TEXTURE, &unit);
  p_glActiveTexture(GL_TEXTURE0);
  p_glGetIntegerv(TEXTURE_BINDING, &bound); p_glGetVertexAttribiv(0, ATTRIB_ON, &attrib);
  p_glGetIntegerv(BLEND_SRC_RGB, &s1); p_glGetIntegerv(BLEND_DST_RGB, &d1); p_glGetIntegerv(BLEND_SRC_A, &s2); p_glGetIntegerv(BLEND_DST_A, &d2);
  for (int i = 0; i < 5; i++) if ((on[i] = p_glIsEnabled(switches[i])) && i) p_glDisable(switches[i]);
  p_glPixelStorei(GL_UNPACK_ALIGNMENT, 4);
  if (first) state = set_up();
  if (state > 0) {
    p_glEnable(GL_BLEND);
    p_glBlendFunc(1 /* GL_ONE */, 0x0303 /* GL_ONE_MINUS_SRC_ALPHA */);
    p_glUseProgram(program);
    p_glBindBuffer(GL_ARRAY_BUFFER, 0);
    p_glEnableVertexAttribArray(0);
    for (int i = 0; i < VIEWS; i++) draw(&view[i], port[3]);
    if (first) ihu_log(L"[screen] first picture, window %d x %d, OpenGL error %u", port[2], port[3], p_glGetError());
  }
  if (!attrib) p_glDisableVertexAttribArray(0);
  for (int i = 0; i < 5; i++) if (on[i]) p_glEnable(switches[i]);
  if (!on[0]) p_glDisable(GL_BLEND);
  p_glBlendFuncSeparate((GLenum)s1, (GLenum)d1, (GLenum)s2, (GLenum)d2);
  p_glPixelStorei(GL_UNPACK_ALIGNMENT, align);
  p_glBindTexture(GL_TEXTURE_2D, (GLuint)bound); p_glActiveTexture((GLenum)unit);
  p_glBindBuffer(GL_ARRAY_BUFFER, (GLuint)buffer); p_glUseProgram((GLuint)was_program);
  p_glViewport(port[0], port[1], port[2], port[3]);
  for (int i = 0; i < VIEWS; i++) view[i].picture = 0;
}
