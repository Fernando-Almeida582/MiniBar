using System;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Windows.Interop;
using MeuPlayer;

static class Program
{
    [DllImport("user32.dll")] static extern nint GetForegroundWindow();
    [DllImport("user32.dll", EntryPoint="GetWindowLongW")] static extern int GetWindowLong(nint window,int index);
    [DllImport("user32.dll")] static extern bool SetWindowPos(nint window,nint after,int x,int y,int width,int height,uint flags);
    [DllImport("user32.dll")] static extern nint GetWindow(nint window,uint command);
    [STAThread]
    static int Main()
    {
        int checks=0;
        void Check(bool result,string name){if(!result)throw new Exception(name);checks++;}
        var assembly=typeof(PlayerWindow).Assembly;
        Check(assembly.GetName().Name=="MiniBar","MiniBar assembly identity");
        var branding=assembly.GetType("MeuPlayer.BrandAssets")!;
        var loadIcon=branding.GetMethod("LoadTrayIcon",BindingFlags.NonPublic|BindingFlags.Static)!;
        foreach(bool light in new[]{false,true})
        {
            using var icon=(System.Drawing.Icon)loadIcon.Invoke(null,[light])!;
            using var bitmap=icon.ToBitmap();
            Check(icon.Width==32 && icon.Height==32,"tray icon 32px");
            Check(bitmap.GetPixel(0,0).A==0,"transparent tray background");
            bool found=false;
            for(int y=0;y<32;y++)for(int x=0;x<32;x++)
                if(bitmap.GetPixel(x,y).A>200)found=true;
            Check(found,"tray glyph survives disposed resource stream");
        }
        var window=new PlayerWindow();
        try
        {
            Check(window.Title=="MiniBar","window renamed");
            Check(window.Icon!=null,"window has packaged icon");
            Check(window.FindResource(typeof(System.Windows.Controls.ToolTip)) is System.Windows.Style,"tooltip foreground style packaged");
        }
        finally {window.Close();}
        var native=assembly.GetType("MeuPlayer.Native")!;
        var rect=native.GetNestedType("Rect",BindingFlags.NonPublic)!;
        object Rect(int left,int top,int right,int bottom){
            object value=Activator.CreateInstance(rect)!;
            foreach(var field in new[]{("Left",left),("Top",top),("Right",right),("Bottom",bottom)})
                rect.GetField(field.Item1)!.SetValue(value,field.Item2);
            return value;
        }
        var covers=native.GetMethod("CoversMonitor",BindingFlags.NonPublic|BindingFlags.Static)!;
        bool Covers(object candidate,object monitor)=>(bool)covers.Invoke(null,[candidate,monitor])!;
        object screen=Rect(0,0,1920,1080);
        Check(Covers(screen,screen),"exact fullscreen");
        Check(Covers(Rect(-8,-8,1928,1088),screen),"overscan borders");
        Check(Covers(Rect(1,1,1919,1079),screen),"one pixel rounding");
        Check(!Covers(Rect(-8,-8,1928,1040),screen),"maximized with visible taskbar");
        Check(!Covers(Rect(0,0,1280,720),screen),"windowed game");
        Check(Covers(Rect(-2560,0,0,1440),Rect(-2560,0,0,1440)),"secondary negative coordinates");
        Check(!Covers(screen,Rect(-2560,0,0,1440)),"other monitor unaffected");
        Check(Covers(Rect(-2,-2,3842,2162),Rect(0,0,3840,2160)),"4K physical coordinates");
        Check(!Covers(Rect(0,0,0,0),screen),"empty bounds rejected");
        var prefsType=assembly.GetType("MeuPlayer.PlayerPreferences")!;
        var upgrade=prefsType.GetMethod("Upgrade",BindingFlags.NonPublic|BindingFlags.Static)!;
        object prefs=Activator.CreateInstance(prefsType,true)!;
        var hide=prefsType.GetProperty("HideInFullScreen")!;
        hide.SetValue(prefs,false);upgrade.Invoke(null,[prefs]);
        Check((bool)hide.GetValue(prefs)!,"old preferences enable fullscreen hiding");
        hide.SetValue(prefs,false);upgrade.Invoke(null,[prefs]);
        Check(!(bool)hide.GetValue(prefs)!,"explicit new opt-out survives upgrade");
        Check(!(bool)prefsType.GetProperty("DockBehind")!.GetValue(prefs)!,"dock-behind is opt-in");
        // Real HWNDs, off-screen and non-activating: exercise native Z-order without disturbing a game.
        HwndSource Make(string name)=>new(new HwndSourceParameters(name){
            PositionX=-10000,PositionY=-10000,Width=32,Height=32,
            WindowStyle=unchecked((int)0x90000000),ExtendedWindowStyle=0x08000080});
        using var other=Make("MeuPlayer behavior test covering window");
        using var player=Make("MeuPlayer behavior test player");
        var fullscreen=native.GetMethod("IsFullScreenWindow",BindingFlags.NonPublic|BindingFlags.Static)!;
        Check((bool)fullscreen.Invoke(null,[other.Handle,player.Handle,Rect(-10000,-10000,-9968,-9968)])!,"actual HWND fullscreen bounds");
        Check(!(bool)fullscreen.Invoke(null,[other.Handle,player.Handle,screen])!,"actual HWND does not cover another monitor");
        Check(!(bool)fullscreen.Invoke(null,[player.Handle,player.Handle,Rect(-10000,-10000,-9968,-9968)])!,"own HWND excluded");
        nint foreground=GetForegroundWindow();
        var present=native.GetMethod("PresentDockBehind",BindingFlags.NonPublic|BindingFlags.Static)!;
        SetWindowPos(player.Handle,-1,0,0,0,0,0x13);
        present.Invoke(null,[player.Handle,-10000,-10000,other.Handle]);
        Check((GetWindowLong(player.Handle,-20)&8)==0,"removed topmost");
        bool below=false;for(nint w=GetWindow(player.Handle,3);w!=0;w=GetWindow(w,3))if(w==other.Handle){below=true;break;}
        Check(below,"behind specified normal window");
        Check(GetForegroundWindow()==foreground,"does not steal focus");
        SetWindowPos(other.Handle,-1,0,0,0,0,0x13);
        present.Invoke(null,[player.Handle,-10000,-10000,other.Handle]);
        Check((GetWindowLong(player.Handle,-20)&8)==0,"topmost foreground cannot promote player");
        native.GetMethod("PresentDocked",BindingFlags.NonPublic|BindingFlags.Static)!.Invoke(null,[player.Handle,-10000,-10000]);
        Check((GetWindowLong(player.Handle,-20)&8)!=0,"normal dock mode regains topmost");
        var bring=native.GetMethod("BringPopupForward",BindingFlags.NonPublic|BindingFlags.Static)!;
        for(int i=0;i<3;i++)
        {
            native.GetMethod("PresentDocked",BindingFlags.NonPublic|BindingFlags.Static)!.Invoke(null,[player.Handle,-10000,-10000]);
            bring.Invoke(null,[other.Handle]);
            bool overlayAbove=false;
            for(nint w=GetWindow(player.Handle,3);w!=0;w=GetWindow(w,3))if(w==other.Handle){overlayAbove=true;break;}
            Check(overlayAbove,"popup above owner after repeated dock positioning");
        }
        Check(GetForegroundWindow()==foreground,"popup promotion does not steal focus");
        var shell=native.GetMethod("IsShellProcess",BindingFlags.NonPublic|BindingFlags.Static)!;
        Check((bool)shell.Invoke(null,["StartMenuExperienceHost"])!,"Start excluded");
        Check((bool)shell.Invoke(null,["SearchHost"])!,"Search excluded");
        Check(!(bool)shell.Invoke(null,["SomeGame"])!,"game not excluded");
        var resolve=typeof(PlayerWindow).GetMethod("ResolveUniformScale",BindingFlags.NonPublic|BindingFlags.Static)!;
        double Scale(double dpi,double max,double height,double bar,bool enabled=true,bool floating=false)=>(double)resolve.Invoke(null,new object[]{dpi,max,height,bar,enabled,floating})!;
        Check(Math.Abs(Scale(1,1.25,35,48)-1.25)<0.0001,"100 percent monitor grows to common size");
        Check(Scale(1.25,1.25,35,60)==1,"125 percent monitor remains unchanged");
        Check(Math.Abs(35*Scale(1,1.25,35,48)-35*1.25*Scale(1.25,1.25,35,60))<0.001,"physical heights match across mixed DPI");
        Check(35*Scale(1,2,35,48)<=44.001,"taskbar height limits enlargement");
        Check(Scale(1,1.25,35,48,false)==1,"opt-out preserves Windows scaling");
        Check(Scale(1,1.25,35,48,true,true)==1,"floating layout preserves original behavior");
        Check(Scale(0,1.25,35,48)==1,"uninitialized DPI safe");
        var scaled=new System.Windows.Controls.Border{Width=314,Height=35,LayoutTransform=new System.Windows.Media.ScaleTransform(1.25,1.25)};
        scaled.Measure(new System.Windows.Size(double.PositiveInfinity,double.PositiveInfinity));
        Check(Math.Abs(scaled.DesiredSize.Height-43.75)<0.001,"WPF transform reports physical desired height");
        scaled.Arrange(new System.Windows.Rect(new System.Windows.Point(),scaled.DesiredSize));
        Check(Math.Abs(scaled.ActualHeight-35)<0.001,"base height remains stable across layout passes");
        var titleMeasure=typeof(PlayerWindow).GetMethod("MeasureTitleWidth",BindingFlags.Static|BindingFlags.NonPublic)!;
        var titleText=new System.Windows.Controls.TextBlock{FontFamily=new System.Windows.Media.FontFamily("Segoe UI"),FontSize=11,FontWeight=System.Windows.FontWeights.SemiBold};
        double TitleWidth(string title)=>(double)titleMeasure.Invoke(null,new object[]{titleText,title})!;
        Check(TitleWidth("Tonight")==143,"short titles preserve original width");
        Check(TitleWidth("Outkast - So Fresh, So Clean (Official HD Video)")>143,"long titles request available width");
        Check(TitleWidth(new string('W',10000))==4096,"title expansion remains bounded");
        Console.WriteLine($"{checks} native window, DPI and title sizing checks passed.");
        return 0;
    }
}
