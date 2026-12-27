#ifndef TLGP_EGL_ABI_H
#define TLGP_EGL_ABI_H
#include <stdint.h>
typedef void *EGLDisplay; typedef void *EGLConfig; typedef void *EGLSurface; typedef void *EGLContext; typedef int EGLint; typedef unsigned EGLBoolean;
extern EGLDisplay eglGetDisplay(void *);
extern void (*eglGetProcAddress(const char *))(void);
extern EGLDisplay eglGetPlatformDisplay(unsigned, void *, const intptr_t *);
extern EGLBoolean eglInitialize(EGLDisplay,EGLint *,EGLint *);
extern EGLBoolean eglBindAPI(unsigned);
extern EGLBoolean eglChooseConfig(EGLDisplay,const EGLint *,EGLConfig *,EGLint,EGLint *);
extern EGLContext eglCreateContext(EGLDisplay,EGLConfig,EGLContext,const EGLint *);
extern EGLSurface eglCreateWindowSurface(EGLDisplay,EGLConfig,void *,const EGLint *);
extern EGLSurface eglCreatePbufferSurface(EGLDisplay,EGLConfig,const EGLint *);
extern EGLBoolean eglMakeCurrent(EGLDisplay,EGLSurface,EGLSurface,EGLContext);
extern EGLBoolean eglSwapBuffers(EGLDisplay,EGLSurface);
extern EGLBoolean eglSwapInterval(EGLDisplay,EGLint);
extern EGLBoolean eglDestroySurface(EGLDisplay,EGLSurface);
extern EGLBoolean eglDestroyContext(EGLDisplay,EGLContext);
extern EGLBoolean eglTerminate(EGLDisplay);
#define EGL_NONE 0x3038
#define EGL_SURFACE_TYPE 0x3033
#define EGL_WINDOW_BIT 4
#define EGL_PBUFFER_BIT 1
#define EGL_RENDERABLE_TYPE 0x3040
#define EGL_OPENGL_ES2_BIT 4
#define EGL_RED_SIZE 0x3024
#define EGL_GREEN_SIZE 0x3023
#define EGL_BLUE_SIZE 0x3022
#define EGL_ALPHA_SIZE 0x3021
#define EGL_DEPTH_SIZE 0x3025
#define EGL_CONTEXT_CLIENT_VERSION 0x3098
#define EGL_OPENGL_ES_API 0x30A0
#define EGL_WIDTH 0x3057
#define EGL_HEIGHT 0x3056
#define EGL_PLATFORM_WAYLAND_KHR 0x31D8
#define EGL_PLATFORM_SURFACELESS_MESA 0x31DD
typedef unsigned GLuint, GLenum, GLbitfield; typedef int GLint, GLsizei; typedef unsigned char GLboolean; typedef float GLfloat;
extern const unsigned char *glGetString(GLenum);
extern GLuint glCreateShader(GLenum);
extern void glShaderSource(GLuint,GLsizei,const char *const *,const GLint *);
extern void glCompileShader(GLuint);
extern void glGetShaderiv(GLuint,GLenum,GLint *);
extern void glGetShaderInfoLog(GLuint,GLsizei,GLsizei *,char *);
extern void glDeleteShader(GLuint);
extern GLuint glCreateProgram(void);
extern void glAttachShader(GLuint,GLuint);
extern void glBindAttribLocation(GLuint,GLuint,const char *);
extern void glLinkProgram(GLuint);
extern void glGetProgramiv(GLuint,GLenum,GLint *);
extern void glGetProgramInfoLog(GLuint,GLsizei,GLsizei *,char *);
extern void glDeleteProgram(GLuint);
extern void glUseProgram(GLuint);
extern GLint glGetUniformLocation(GLuint,const char *);
extern void glUniform1i(GLint,GLint);
extern void glUniform1f(GLint,GLfloat);
extern void glUniform2f(GLint,GLfloat,GLfloat);
extern void glUniform4f(GLint,GLfloat,GLfloat,GLfloat,GLfloat);
extern void glViewport(GLint,GLint,GLsizei,GLsizei);
extern void glClearColor(GLfloat,GLfloat,GLfloat,GLfloat);
extern void glClear(GLbitfield);
extern void glEnable(GLenum);
extern void glDisable(GLenum);
extern void glBlendFunc(GLenum,GLenum);
extern void glEnableVertexAttribArray(GLuint);
extern void glVertexAttribPointer(GLuint,GLint,GLenum,GLboolean,GLsizei,const void *);
extern void glDrawArrays(GLenum,GLint,GLsizei);
extern void glGenTextures(GLsizei,GLuint *);
extern void glDeleteTextures(GLsizei,const GLuint *);
extern void glActiveTexture(GLenum);
extern void glBindTexture(GLenum,GLuint);
extern void glTexParameteri(GLenum,GLenum,GLint);
extern void glTexImage2D(GLenum,GLint,GLint,GLsizei,GLsizei,GLint,GLenum,GLenum,const void *);
extern void glCopyTexSubImage2D(GLenum,GLint,GLint,GLint,GLint,GLint,GLsizei,GLsizei);
extern void glCopyTexImage2D(GLenum,GLint,GLenum,GLint,GLint,GLsizei,GLsizei,GLint);
extern void glReadPixels(GLint,GLint,GLsizei,GLsizei,GLenum,GLenum,void *);
extern GLenum glGetError(void);
#define GL_VERTEX_SHADER 0x8B31
#define GL_FRAGMENT_SHADER 0x8B30
#define GL_COMPILE_STATUS 0x8B81
#define GL_LINK_STATUS 0x8B82
#define GL_COLOR_BUFFER_BIT 0x4000
#define GL_DEPTH_BUFFER_BIT 0x0100
#define GL_DEPTH_TEST 0x0B71
#define GL_TRIANGLES 4
#define GL_BLEND 0x0BE2
#define GL_SRC_ALPHA 0x0302
#define GL_ONE_MINUS_SRC_ALPHA 0x0303
#define GL_FLOAT 0x1406
#define GL_TRIANGLE_STRIP 5
#define GL_TEXTURE_2D 0x0DE1
#define GL_TEXTURE0 0x84C0
#define GL_TEXTURE_MIN_FILTER 0x2801
#define GL_TEXTURE_MAG_FILTER 0x2800
#define GL_TEXTURE_WRAP_S 0x2802
#define GL_TEXTURE_WRAP_T 0x2803
#define GL_LINEAR 0x2601
#define GL_CLAMP_TO_EDGE 0x812F
#define GL_ALPHA 0x1906
#define GL_RGBA 0x1908
#define GL_UNSIGNED_BYTE 0x1401
#define GL_RENDERER 0x1F01
#endif
