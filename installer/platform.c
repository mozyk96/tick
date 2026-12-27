/* Narrow filesystem/permission bridge; installation policy lives in Tick. */
#include <stdint.h>
#include <string.h>
#ifdef _WIN32
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <wchar.h>
static int widen(const char *path, wchar_t out[4096]){
    return MultiByteToWideChar(CP_UTF8,MB_ERR_INVALID_CHARS,path,-1,out,4096)>0;
}
uint32_t setup_kind(const char *path){
    wchar_t wide[4096];
    if(!widen(path,wide)) return 4;
    DWORD a=GetFileAttributesW(wide);
    if(a==INVALID_FILE_ATTRIBUTES){
        DWORD e=GetLastError();
        return e==ERROR_FILE_NOT_FOUND||e==ERROR_PATH_NOT_FOUND?0:4;
    }
    if(a&FILE_ATTRIBUTE_REPARSE_POINT) return 3;
    return a&FILE_ATTRIBUTE_DIRECTORY?2:1;
}
uint32_t setup_executable(const char *path){return setup_kind(path)==1;}
/* Per-user registry, never system PATH. Preserve the registry value type. */
uint32_t setup_windows_path(const char *prefix,uint32_t enable){
    wchar_t base[4096], bin[4096], sdk[4096], old[32768], next[32768];
    if(!widen(prefix,base))return 0;
    for(wchar_t *p=base; *p; ++p)if(*p==L'/')*p=L'\\';
    if(wcslen(base)>4000)return 0;
    wcscpy(bin,base);wcscat(bin,L"\\current\\bin");
    wcscpy(sdk,base);wcscat(sdk,L"\\current\\stdlib");
    HKEY key;
    if(RegCreateKeyExW(HKEY_CURRENT_USER,L"Environment",0,NULL,0,KEY_QUERY_VALUE|KEY_SET_VALUE,NULL,&key,NULL)!=ERROR_SUCCESS)return 0;
    DWORD type=REG_EXPAND_SZ, bytes=sizeof(old);
    LONG err=RegQueryValueExW(key,L"Path",NULL,&type,(BYTE*)old,&bytes);
    if(err==ERROR_FILE_NOT_FOUND){old[0]=0;type=REG_EXPAND_SZ;}
    else if(err!=ERROR_SUCCESS||(type!=REG_SZ&&type!=REG_EXPAND_SZ)||bytes<sizeof(wchar_t)||bytes%sizeof(wchar_t)||old[bytes/sizeof(wchar_t)-1]!=0){RegCloseKey(key);return 0;}
    next[0]=0; size_t used=0; int found=0;
    for(wchar_t *start=old; *start;){
        wchar_t *end=wcschr(start,L';');
        if(end)*end=0;
        int match=_wcsicmp(start,bin)==0;
        found|=match;
        if(enable||!match){
            size_t n=wcslen(start);
            if(used+n+2>=32768){RegCloseKey(key);return 0;}
            if(used)next[used++]=L';';
            memcpy(next+used,start,n*sizeof(wchar_t));used+=n;next[used]=0;
        }
        if(!end)break;start=end+1;
    }
    if(enable&&!found){
        size_t n=wcslen(bin);
        if(used+n+2>=32768){RegCloseKey(key);return 0;}
        if(used)next[used++]=L';';
        memcpy(next+used,bin,(n+1)*sizeof(wchar_t));used+=n;
    }
    err=RegSetValueExW(key,L"Path",0,type,(BYTE*)next,(DWORD)((used+1)*sizeof(wchar_t)));
    if(err==ERROR_SUCCESS&&enable)err=RegSetValueExW(key,L"TICK_STDLIB",0,REG_SZ,(BYTE*)sdk,(DWORD)((wcslen(sdk)+1)*sizeof(wchar_t)));
    else if(err==ERROR_SUCCESS&&!enable){
        DWORD n=sizeof(old), t=0;
        if(RegQueryValueExW(key,L"TICK_STDLIB",NULL,&t,(BYTE*)old,&n)==ERROR_SUCCESS&&n>=sizeof(wchar_t)&&n%sizeof(wchar_t)==0&&old[n/sizeof(wchar_t)-1]==0&&_wcsicmp(old,sdk)==0)err=RegDeleteValueW(key,L"TICK_STDLIB");
    }
    RegCloseKey(key);
    if(err!=ERROR_SUCCESS)return 0;
    SendMessageTimeoutW(HWND_BROADCAST,WM_SETTINGCHANGE,0,(LPARAM)L"Environment",SMTO_ABORTIFHUNG,2000,NULL);
    return 1;
}

#else
#include <sys/stat.h>
#include <errno.h>
uint32_t setup_kind(const char *path){
    struct stat st;
    if(lstat(path,&st)<0)return errno==ENOENT||errno==ENOTDIR?0:4;
    if(S_ISREG(st.st_mode))return 1;
    if(S_ISDIR(st.st_mode))return 2;
    return 3;
}
uint32_t setup_executable(const char *path){
    return setup_kind(path)==1&&chmod(path,0755)==0;
}
#endif
#ifndef _WIN32
uint32_t setup_windows_path(const char *prefix,uint32_t enable){(void)prefix;(void)enable;return 0;}
#endif

#ifdef _WIN32
#include <shlobj.h>
uint32_t setup_pick_folder(char *output) {
    HRESULT init = CoInitializeEx(NULL, COINIT_APARTMENTTHREADED);
    if (FAILED(init)) return 2;
    BROWSEINFOW info = {0};
    info.lpszTitle = L"Choose Tick installation folder";
    info.ulFlags = BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE;
    PIDLIST_ABSOLUTE item = SHBrowseForFolderW(&info);
    uint32_t result = 0;
    if (item) {
        wchar_t path[MAX_PATH];
        if (SHGetPathFromIDListW(item,path) &&
            WideCharToMultiByte(CP_UTF8,WC_ERR_INVALID_CHARS,path,-1,output,4096,NULL,NULL)>0) result=1;
        else result=2;
        CoTaskMemFree(item);
    }
    CoUninitialize();
    return result;
}
#else
#include <stdio.h>
#include <sys/wait.h>
uint32_t setup_pick_folder(char *output) {
    FILE *dialog=popen("if command -v kdialog >/dev/null 2>&1 && [ \"$XDG_CURRENT_DESKTOP\" = KDE ]; then kdialog --getexistingdirectory \"$HOME\" --title 'Choose Tick installation folder'; elif command -v zenity >/dev/null 2>&1; then zenity --file-selection --directory --title='Choose Tick installation folder'; elif command -v kdialog >/dev/null 2>&1; then kdialog --getexistingdirectory \"$HOME\" --title 'Choose Tick installation folder'; else exit 127; fi","r");
    if(!dialog)return 2;
    char *line=fgets(output,4096,dialog);
    int status=pclose(dialog);
    if(status==-1||!WIFEXITED(status))return 2;
    if(WEXITSTATUS(status)==1)return 0;
    if(WEXITSTATUS(status)!=0||!line)return 2;
    size_t length=strlen(output);
    if(!length||output[length-1]!='\n')return 2;
    output[length-1]=0;
    return 1;
}
#endif

// Observe a child without reaping it; Tick's sys.wait retains ownership.
#ifdef _WIN32
uint32_t setup_child_ready(uintptr_t handle) {
    if(!handle)return 2;
    DWORD result=WaitForSingleObject((HANDLE)handle,0);
    return result==WAIT_OBJECT_0?1:result==WAIT_TIMEOUT?0:2;
}
#else
#include <signal.h>
uint32_t setup_child_ready(uintptr_t handle) {
    if(!handle||handle>2147483647u)return 2;
    siginfo_t info;
    memset(&info,0,sizeof(info));
    int result;
    do { result=waitid(P_PID,(id_t)handle,&info,WEXITED|WNOHANG|WNOWAIT); } while(result<0&&errno==EINTR);
    if(result<0)return 2;
    return info.si_pid?1:0;
}
#endif
