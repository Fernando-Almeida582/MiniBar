using System;
using System.Collections.Generic;
using System.Linq;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Media.Imaging;

namespace MeuPlayer;

public partial class PlayerWindow
{
    private double uniformScale = 1;
    internal static double ResolveUniformScale(double dpi, double maximumDpi, double baseHeight,
        double taskbarHeight, bool enabled, bool floating)
    {
        if (!enabled || floating || dpi <= 0 || baseHeight <= 0) return 1;
        double scale = Math.Max(1, maximumDpi / dpi);
        if (taskbarHeight > 0) scale = Math.Min(scale, Math.Max(1, (taskbarHeight - 4) / (baseHeight * dpi)));
        return scale;
    }
    private void UpdateMonitorScale(double dpi, Native.Rect bounds, Native.Rect work)
    {
        double next = ResolveUniformScale(dpi, Native.MaximumMonitorScale(), Frame.ActualHeight,
            bounds.Bottom - work.Bottom, preferences.UniformMonitorSize, floating);
        if (Math.Abs(next - uniformScale) < 0.001) return;
        uniformScale = next;
        var transform = new System.Windows.Media.ScaleTransform(next, next);
        transform.Freeze();
        Frame.LayoutTransform = transform;
        UpdateLayout();
    }
    private readonly PlayerWindow? controller;
    private Native.Display? display;
    private readonly Dictionary<nint, PlayerWindow> additionalDisplays = new();
    private IReadOnlyList<PeripheralBattery.Reading>? batteryReadings;

    private void RefreshDisplays()
    {
        if (floating)
        {
            CloseAdditionalDisplays();
            return;
        }
        UpdateAdditionalDisplays(Native.Displays());
    }

    private void UpdateAdditionalDisplays(IReadOnlyList<Native.Display> displays)
    {
        if (displays.Count == 0) return;
        var secondary = displays.Where(item => !item.Primary).ToDictionary(item => item.Handle);
        foreach (nint removed in additionalDisplays.Keys.Where(handle => !secondary.ContainsKey(handle)).ToArray())
        {
            additionalDisplays.Remove(removed, out var copy);
            copy!.Close();
        }
        foreach (var (handle, target) in secondary)
        {
            if (!additionalDisplays.TryGetValue(handle, out var copy))
            {
                copy = new PlayerWindow(this, target);
                additionalDisplays.Add(handle, copy);
                copy.Closed += (_, _) =>
                {
                    seekFlyout?.CloseIfTarget(copy.OpenSource);
                    additionalDisplays.Remove(handle);
                };
                copy.Show();
            }
            copy.display = target;
            copy.CopyDisplayState();
            copy.Place();
        }
    }

    private void CloseAdditionalDisplays()
    {
        var copies = additionalDisplays.Values.ToArray();
        additionalDisplays.Clear();
        foreach (var copy in copies) copy.Close();
    }

    private void CopyDisplaySettings()
    {
        mediaVisible = controller!.mediaVisible;
        batteryVisible = controller.batteryVisible;
        ApplyMenu();
    }

    private void CopyDisplayState()
    {
        var source = controller!;
        lyricTrackKey = source.lyricTrackKey;
        preferredLyricWidth = source.preferredLyricWidth;
        trackTitle = source.trackTitle;
        if (lyricLine != source.lyricLine) ShowLyricLine(source.lyricLine);
        Track.Text = source.Track.Text;
        Artist.Text = source.Artist.Text;
        OpenSource.IsEnabled = source.OpenSource.IsEnabled;
        OpenSource.ToolTip = source.OpenSource.ToolTip;
        Previous.IsEnabled = source.Previous.IsEnabled;
        Next.IsEnabled = source.Next.IsEnabled;
        Play.IsEnabled = source.Play.IsEnabled;
        Play.Content = source.Play.Content;
        Play.ToolTip = source.Play.ToolTip;
        AutomationProperties.SetName(Play, (string?)source.Play.ToolTip ?? "Reproduzir");
        bool paused = source.Play.ReadLocalValue(Control.BackgroundProperty) != DependencyProperty.UnsetValue;
        bool highlighted = Play.ReadLocalValue(Control.BackgroundProperty) != DependencyProperty.UnsetValue;
        if (paused && !highlighted)
            Play.SetResourceReference(Control.BackgroundProperty, "PlayerHover");
        else if (!paused && highlighted)
            Play.ClearValue(Control.BackgroundProperty);
        SetArtwork(source.Cover.Source as BitmapSource);

        if (batteryUnavailable != source.batteryUnavailable || !ReferenceEquals(batteryReadings, source.batteryReadings))
        {
            batteryUnavailable = source.batteryUnavailable;
            ShowBatteries(source.batteryReadings ?? Array.Empty<PeripheralBattery.Reading>());
        }
    }
}




