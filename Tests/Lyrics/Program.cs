using System;
using System.Reflection;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using MeuPlayer;

static class Program
{
    [STAThread]
    static int Main()
    {
        int checks = 0;
        void Check(bool value) { if (!value) throw new Exception($"Failed check {checks + 1}"); checks++; }
        var text = new TextBlock { FontFamily = new FontFamily("Segoe UI"), FontSize = 11, FontWeight = FontWeights.SemiBold };
        var measure = typeof(PlayerWindow).GetMethod("MeasureLyricWidth", BindingFlags.Static | BindingFlags.NonPublic)!;
        double Width(string line, double prior) => (double)measure.Invoke(null, [text, line, prior])!;
        double shortLine = Width("Uma linha curta", 235);
        double longLine = Width("Senhoras e senhores, a partir desse exato momento a letra completa pode ocupar o espaço disponível", 235);
        Check(shortLine == 235);
        Check(longLine > 235);
        Check(Width("curta", longLine) == longLine);
        Check(Width("outra faixa", 235) == 235);
        text.FontSize = 16;
        Check(Width("Senhoras e senhores, a partir desse exato momento a letra completa pode ocupar o espaço disponível", 235) > longLine);
        Check(Width(new string('W', 10000), 235) == 4096);
        var type = typeof(PlayerWindow).Assembly.GetType("MeuPlayer.TaskbarSpace")!;
        var choose = type.GetMethod("ChooseSide", BindingFlags.Static | BindingFlags.NonPublic)!;
        (int X, int Width)? Slot(int requested, (int Left, int Right)[] occupied, bool right = false)
        {
            object slot = choose.Invoke(null, [0, 1200, occupied, requested, 250, 8, right]);
            if (slot == null) return null;
            var t = slot.GetType();
            return ((int)t.GetProperty("X")!.GetValue(slot)!, (int)t.GetProperty("Width")!.GetValue(slot)!);
        }
        Check(Slot(600, [(700, 900)]) is { Width: 600, X: 0 });
        Check(Slot(600, [(400, 900)]) is { Width: 392, X: 0 });
        Check(Slot(600, [(100, 1100)]) is null);
        Check(Slot(600, [(400, 900)], true) is { Width: 292, X: 908 });
        Check(Slot((int)Math.Ceiling(longLine + 180), [(700, 900)]) is { } fitted && fitted.X + fitted.Width <= 692);
        Console.WriteLine($"{checks} lyric sizing and taskbar gap checks passed.");
        return 0;
    }
}
