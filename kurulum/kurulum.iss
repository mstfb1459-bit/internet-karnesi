; İnternet Karnesi kurulum programı: ISCC /DKaynak=<release klasörü> kurulum.iss
#define Ad "İnternet Karnesi"
#define Kimlik "2186411A-BB39-50EA-A6F4-940CF7B39122"
#define Exe "InternetKarnesi.exe"
#ifndef Kaynak
  #define Kaynak SourcePath + "..\target\release"
#endif
#define Surum GetStringFileInfo(Kaynak + "\" + Exe, "ProductVersion")
#define Site "https://github.com/mstfb1459-bit/internet-karnesi"
#ifndef Cikti
  #define Cikti SourcePath + "..\indir"
#endif
#define CiktiAdi "InternetKarnesi-Setup"
#define Simge SourcePath + "logo.ico"
#define Resim SourcePath + "logo.png"
#define YanResim SourcePath + "yan.png"
#define Kilit "Local\Corseus.InternetKarnesi"
#define Veri "{localappdata}\Corseus\InternetKarnesi"

#include "sablon.iss"

[Files]
Source: "{#Kaynak}\{#Exe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: none; ValueName: "Corseus InternetKarnesi"; Flags: uninsdeletevalue
