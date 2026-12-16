// 테스트용 CLAP ABI 구현. 13프레임 지연과 389프레임 잔향을 보고한다.
#include <stdint.h>
#include <stdbool.h>
#include <string.h>

typedef unsigned int U;
typedef struct{U a,b,c;} V;
typedef struct{float **data;void *other;U ch,lat;uint64_t mask;} Buffer;
typedef struct{U size,time;uint16_t space,type;U flags;} Header;
typedef struct{Header h;int id;int16_t port,channel,key;double velocity;} Note;
typedef struct{Header h;U id;void*cookie;int voice;int16_t port,channel,key;double value;} Param;
typedef struct {void *ctx; U(*size)(void*); Header*(*get)(void*,U);} Events;
typedef struct{int64_t time; U n;void *transport;Buffer *x,*y;U ni,no;Events *events;} Proc;
static const char* feat[]={SYNTH?"instrument":"audio-effect",0};
static struct {V v;const char *id,*name,*vendor,*url,*manual,*support,*version,*desc;const char**features;} desc={{1,2,0},"amigo.test","probe","local","","","","1","",feat};
static bool init(void*p){return true;}
static bool activate(void*p,double r,U a,U b){return r==48000.;}
static void noop(void*p){}
static void drop(void){}
static float volume=0.5f,tone=0,ring[2][13];
static U phase;
static void reset(void*p){phase=0;tone=0;memset(ring,0,sizeof(ring));}
static int run(void*p,Proc*f){
 U e=0,n=f->events->size(f->events);
 for(U i=0;i<f->n;i++){
   while(e<n){
     Header*h=f->events->get(f->events,e);
     if(h->time>i)break;
     if(h->type==0)tone=((Note*)h)->velocity;
     if(h->type==1)tone=0;
     if(h->type==5)volume=((Param*)h)->value;
     e++;
   }
   for(int c=0;c<2;c++){
     f->y->data[c][i]=ring[c][phase];
     ring[c][phase]=(SYNTH?tone:f->x->data[c][i])*volume;
   }
   phase=(phase+1)%13;
 }
 return 1;
}
static U ports(void*p,bool in){return SYNTH&&in?0:1;}
static bool info(void*p,U i,bool in,void *out){((U*)out)[66]=2;return true;}
static U notes(void*p,bool in){return 1;}
static bool ninfo(void*p,U i,bool in,void *out){((U*)out)[1]=1;return true;}
static U delay(void*p){return 13;}
static U tail(void*p){return 389;}
static U count(void*p){return 1;}
typedef struct{U id,flags;void*cookie;char name[256],module[1024];double min,max,def;} PI;
static bool pinfo(void*p,U i,PI*out){out->id=117;strcpy(out->name,"Gain");out->min=0;out->max=1;out->def=volume;return true;}
static bool val(void*p,U id,double*out){*out=volume;return true;}
static bool floating(void*p,void*api,bool f){return f;}
static bool show(void*p){return true;}
static void close_gui(void*p){}
static void *ext(void*p,const char*id){
 static void *ports_api[]={ports,info},*ns[]={notes,ninfo},*lat[]={delay},*t[]={tail},*par[]={count,pinfo,val,0,0,0},*gui[]={floating,0,floating,close_gui,0,0,0,0,0,0,0,0,0,show,init};
 if(!strcmp(id,"clap.audio-ports"))return ports_api;
 if(!strcmp(id,"clap.note-ports"))return ns;
 if(!strcmp(id,"clap.latency"))return lat;
 if(!strcmp(id,"clap.tail"))return t;
 if(!strcmp(id,"clap.params"))return par;
 if(!strcmp(id,"clap.gui"))return gui;
 return 0;
}
static void *create(void*f,void*h,const char*id){static void *plugin[]={&desc,0,init,noop,activate,noop,init,noop,reset,run,ext,noop};return plugin;}
static void* get(void*f,U n){return &desc;}
static void *factory(const char*id){static void*api[]={count,get,create};return api;}
struct {V v;void *i,*d,*f;} clap_entry={{1,2,0},init,drop,factory};
