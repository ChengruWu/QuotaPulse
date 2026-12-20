[CmdletBinding()]
param(
    [ValidateRange(0, 100)]
    [int]$Percent = 86,

    [string]$Source = 'GEMINI',

    [string]$Window = '5H',

    [string]$Reset = '22:25',

    [string]$Secondary = '',

    [ValidateSet('zh', 'en')]
    [string]$Lang = 'zh',

    [ValidateRange(1, 5)]
    [int]$Layer = 5,

    [ValidateSet('col', 'row')]
    [string]$ScanOrder = 'col',

    [ValidateRange(1, 20)]
    [int]$PacketDelayMs = 3,

    [string]$PreviewPath = '',

    [switch]$PreviewOnly,

    [switch]$Push,

    [switch]$Force
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

if (-not $PreviewOnly -and -not $Push) {
    $PreviewOnly = $true
}

if ([string]::IsNullOrWhiteSpace($PreviewPath)) {
    $PreviewPath = Join-Path $env:TEMP 'cmk75-preview.png'
}
$PreviewPath = [System.IO.Path]::GetFullPath($PreviewPath)
$previewDir = Split-Path -Parent $PreviewPath
if (-not (Test-Path $previewDir)) {
    New-Item -ItemType Directory -Path $previewDir -Force | Out-Null
}

Add-Type -AssemblyName System.Drawing

if (-not ('Cmk75ScreenTool' -as [type])) {
    Add-Type -ReferencedAssemblies @('System.Drawing') -TypeDefinition @"
using System;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using System.Drawing.Text;
using System.Runtime.InteropServices;
using System.Threading;

public static class Cmk75ScreenTool
{
    public const int ScreenWidth = 240;
    public const int ScreenHeight = 135;

    private const ushort VendorId = 0x3151;
    private const ushort ProductId = 0x4015;
    private const ushort TargetUsagePage = 0xFFFF;
    private const ushort TargetUsage = 0x0002;
    private const byte CmdGetDeviceId = 0x8F;
    private const byte CmdGetLedParam = 0x87;
    private const byte CmdGetTftLcdData = 0xA5; // 165
    private const byte CmdSetTftLcdData = 0x25; // 37

    [StructLayout(LayoutKind.Sequential)]
    private struct SP_DEVICE_INTERFACE_DATA
    {
        public int cbSize;
        public Guid InterfaceClassGuid;
        public int Flags;
        public IntPtr Reserved;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct HIDD_ATTRIBUTES
    {
        public int Size;
        public ushort VendorID;
        public ushort ProductID;
        public ushort VersionNumber;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct HIDP_CAPS
    {
        public ushort Usage;
        public ushort UsagePage;
        public ushort InputReportByteLength;
        public ushort OutputReportByteLength;
        public ushort FeatureReportByteLength;
        [MarshalAs(UnmanagedType.ByValArray, SizeConst = 17)]
        public ushort[] Reserved;
        public ushort NumberLinkCollectionNodes;
        public ushort NumberInputButtonCaps;
        public ushort NumberInputValueCaps;
        public ushort NumberInputDataIndices;
        public ushort NumberOutputButtonCaps;
        public ushort NumberOutputValueCaps;
        public ushort NumberOutputDataIndices;
        public ushort NumberFeatureButtonCaps;
        public ushort NumberFeatureValueCaps;
        public ushort NumberFeatureDataIndices;
    }

    [DllImport("hid.dll")]
    private static extern void HidD_GetHidGuid(out Guid hidGuid);

    [DllImport("hid.dll")]
    private static extern bool HidD_GetAttributes(IntPtr handle, ref HIDD_ATTRIBUTES attrs);

    [DllImport("hid.dll")]
    private static extern bool HidD_GetPreparsedData(IntPtr handle, out IntPtr preparsed);

    [DllImport("hid.dll")]
    private static extern bool HidD_FreePreparsedData(IntPtr preparsed);

    [DllImport("hid.dll")]
    private static extern int HidP_GetCaps(IntPtr preparsed, out HIDP_CAPS caps);

    [DllImport("hid.dll", SetLastError = true)]
    private static extern bool HidD_SetFeature(IntPtr handle, byte[] data, int len);

    [DllImport("hid.dll", SetLastError = true)]
    private static extern bool HidD_GetFeature(IntPtr handle, byte[] data, int len);

    [DllImport("setupapi.dll", CharSet = CharSet.Unicode)]
    private static extern IntPtr SetupDiGetClassDevs(ref Guid classGuid, string enumerator, IntPtr hwndParent, uint flags);

    [DllImport("setupapi.dll")]
    private static extern bool SetupDiEnumDeviceInterfaces(IntPtr devInfo, IntPtr devInfoData, ref Guid interfaceClassGuid, uint memberIndex, ref SP_DEVICE_INTERFACE_DATA data);

    [DllImport("setupapi.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    private static extern bool SetupDiGetDeviceInterfaceDetail(IntPtr devInfo, ref SP_DEVICE_INTERFACE_DATA data, IntPtr detail, uint detailSize, out uint requiredSize, IntPtr devInfoData);

    [DllImport("setupapi.dll")]
    private static extern bool SetupDiDestroyDeviceInfoList(IntPtr devInfo);

    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    private static extern IntPtr CreateFile(string fileName, uint desiredAccess, uint shareMode, IntPtr secAttrs, uint creationDisp, uint flags, IntPtr template);

    [DllImport("kernel32.dll")]
    private static extern bool CloseHandle(IntPtr handle);

    private static GraphicsPath CreateRoundedRect(RectangleF bounds, float radius)
    {
        float d = radius * 2f;
        var path = new GraphicsPath();
        if (radius <= 0f)
        {
            path.AddRectangle(bounds);
            return path;
        }
        path.AddArc(bounds.X, bounds.Y, d, d, 180, 90);
        path.AddArc(bounds.Right - d, bounds.Y, d, d, 270, 90);
        path.AddArc(bounds.Right - d, bounds.Bottom - d, d, d, 0, 90);
        path.AddArc(bounds.X, bounds.Bottom - d, d, d, 90, 90);
        path.CloseFigure();
        return path;
    }

    private static Color[] GetHealthColors(int percent)
    {
        if (percent >= 50)
        {
            // Healthy: QuotaPulse Aurora Blue / Cyan
            return new[] { Color.FromArgb(0x39, 0x7A, 0xE0), Color.FromArgb(0x38, 0xBD, 0xF8), Color.FromArgb(0x16, 0x35, 0x62) };
        }
        if (percent >= 10)
        {
            // Caution: Warm Amber Gold
            return new[] { Color.FromArgb(0xD9, 0x9A, 0x2B), Color.FromArgb(0xFB, 0xBF, 0x24), Color.FromArgb(0x4E, 0x35, 0x10) };
        }
        // Critical: Coral Red
        return new[] { Color.FromArgb(0xE8, 0x5B, 0x4A), Color.FromArgb(0xFB, 0x71, 0x85), Color.FromArgb(0x55, 0x1D, 0x1D) };
    }

    private static Color GetBrandAccent(string source)
    {
        string s = (source ?? "").ToUpperInvariant();
        if (s.Contains("CODEX") || s.Contains("GPT")) return Color.FromArgb(0xFF, 0x7D, 0x62);
        if (s.Contains("3P") || s.Contains("CLAUDE")) return Color.FromArgb(0xA7, 0x8B, 0xFA);
        if (s.Contains("ARGON")) return Color.FromArgb(0x26, 0xB5, 0xC8);
        return Color.FromArgb(0x4B, 0x7B, 0xF5); // Gemini default
    }

    public static Bitmap RenderSingleSourceCard(
        int percent,
        string source,
        string windowLabel,
        string resetText,
        string secondaryText,
        string lang)
    {
        percent = Math.Max(0, Math.Min(100, percent));
        bool isZh = !string.Equals(lang, "en", StringComparison.OrdinalIgnoreCase);

        Color[] health = GetHealthColors(percent);
        Color accentPrimary = health[0];
        Color accentBright = health[1];
        Color accentGlow = health[2];
        Color brandColor = GetBrandAccent(source);

        var bmp = new Bitmap(ScreenWidth, ScreenHeight, PixelFormat.Format32bppArgb);
        using (var g = Graphics.FromImage(bmp))
        {
            g.SmoothingMode = SmoothingMode.AntiAlias;
            g.InterpolationMode = InterpolationMode.HighQualityBicubic;
            g.PixelOffsetMode = PixelOffsetMode.HighQuality;
            g.TextRenderingHint = TextRenderingHint.AntiAliasGridFit;

            // 1. Deep dark background (non-zero RGB everywhere so full 240x135 bounds are preserved)
            using (var bgBrush = new LinearGradientBrush(
                new Rectangle(0, 0, ScreenWidth, ScreenHeight),
                Color.FromArgb(0x0A, 0x0F, 0x1C),
                Color.FromArgb(0x0E, 0x17, 0x2A),
                35f))
            {
                g.FillRectangle(bgBrush, 0, 0, ScreenWidth, ScreenHeight);
            }

            // Soft aurora glow behind hero number
            using (var glowPath = new GraphicsPath())
            {
                glowPath.AddEllipse(-30, -25, 190, 145);
                using (var pgb = new PathGradientBrush(glowPath))
                {
                    pgb.CenterColor = Color.FromArgb(105, accentGlow);
                    pgb.SurroundColors = new[] { Color.FromArgb(0, accentGlow) };
                    g.FillPath(pgb, glowPath);
                }
            }

            // Subtle outer frame border
            using (var borderPath = CreateRoundedRect(new RectangleF(1.5f, 1.5f, ScreenWidth - 3f, ScreenHeight - 3f), 10f))
            using (var borderPen = new Pen(Color.FromArgb(95, accentPrimary), 1.4f))
            {
                g.DrawPath(borderPen, borderPath);
            }

            string fontUi = isZh ? "Microsoft YaHei UI" : "Segoe UI";

            // 2. Top row: Brand pill (left) + Health badge (right)
            string badgeText = string.IsNullOrWhiteSpace(windowLabel)
                ? (source ?? "QUOTA").ToUpperInvariant()
                : string.Format("{0} · {1}", (source ?? "QUOTA").ToUpperInvariant(), windowLabel.ToUpperInvariant());

            using (var badgeFont = new Font("Segoe UI", 9.5f, FontStyle.Bold, GraphicsUnit.Point))
            using (var dotBrush = new SolidBrush(brandColor))
            using (var pillBrush = new SolidBrush(Color.FromArgb(190, 0x16, 0x22, 0x38)))
            using (var pillPen = new Pen(Color.FromArgb(130, brandColor), 1f))
            using (var textBrush = new SolidBrush(Color.FromArgb(0xE8, 0xF0, 0xFE)))
            {
                SizeF textSize = g.MeasureString(badgeText, badgeFont);
                float pillW = Math.Min(154f, textSize.Width + 22f);
                var pillRect = new RectangleF(10f, 9f, pillW, 22f);
                using (var pillPath = CreateRoundedRect(pillRect, 11f))
                {
                    g.FillPath(pillBrush, pillPath);
                    g.DrawPath(pillPen, pillPath);
                }
                g.FillEllipse(dotBrush, 17f, 16.5f, 7f, 7f);
                g.DrawString(badgeText, badgeFont, textBrush, new PointF(27f, 12.2f));
            }

            // Health status badge (top-right)
            string statusText = percent >= 50
                ? (isZh ? "健康" : "OK")
                : (percent >= 10 ? (isZh ? "预警" : "WARN") : (isZh ? "告急" : "LOW"));

            using (var statusFont = new Font(fontUi, 9f, FontStyle.Bold, GraphicsUnit.Point))
            using (var statusBg = new SolidBrush(Color.FromArgb(65, accentPrimary)))
            using (var statusPen = new Pen(Color.FromArgb(180, accentBright), 1f))
            using (var statusFg = new SolidBrush(accentBright))
            {
                SizeF stSize = g.MeasureString(statusText, statusFont);
                float stW = Math.Max(44f, stSize.Width + 14f);
                var stRect = new RectangleF(ScreenWidth - 10f - stW, 9f, stW, 22f);
                using (var stPath = CreateRoundedRect(stRect, 11f))
                {
                    g.FillPath(statusBg, stPath);
                    g.DrawPath(statusPen, stPath);
                }
                var sfCenter = new StringFormat { Alignment = StringAlignment.Center, LineAlignment = StringAlignment.Center };
                g.DrawString(statusText, statusFont, statusFg, new RectangleF(stRect.X, stRect.Y + 0.5f, stRect.Width, stRect.Height), sfCenter);
            }

            // 3. Center hero: Big percentage centered in left pane (x=10..130) + Reset countdown block on right
            string numStr = percent.ToString();
            float numFontSize = (percent == 100) ? 38f : 44f;
            using (var numFont = new Font("Segoe UI", numFontSize, FontStyle.Bold, GraphicsUnit.Point))
            using (var pctFont = new Font("Segoe UI", 18f, FontStyle.Bold, GraphicsUnit.Point))
            using (var numBrush = new SolidBrush(Color.FromArgb(0xF8, 0xFA, 0xFC)))
            using (var pctBrush = new SolidBrush(accentBright))
            {
                var sfTight = StringFormat.GenericTypographic;
                SizeF numSz = g.MeasureString(numStr, numFont, PointF.Empty, sfTight);
                SizeF pctSz = g.MeasureString("%", pctFont, PointF.Empty, sfTight);
                float totalW = numSz.Width + 2f + pctSz.Width;
                float numX = 10f + Math.Max(0f, (120f - totalW) / 2f);
                float numY = (percent == 100) ? 39f : 34f;
                g.DrawString(numStr, numFont, numBrush, new PointF(numX, numY), sfTight);
                g.DrawString("%", pctFont, pctBrush, new PointF(numX + numSz.Width + 2f, numY + (percent == 100 ? 19f : 25f)), sfTight);
            }

            // Vertical divider between hero number and reset info
            using (var divPen = new Pen(Color.FromArgb(65, 0x94, 0xA3, 0xB8), 1f))
            {
                g.DrawLine(divPen, 134f, 44f, 134f, 95f);
            }

            // Right info column: Local absolute reset time + optional secondary / sync time
            string resetTitle = isZh ? "重置时间" : "RESETS AT";
            string resetVal = string.IsNullOrWhiteSpace(resetText) ? "--" : resetText;
            string subLine = !string.IsNullOrWhiteSpace(secondaryText)
                ? secondaryText
                : (isZh ? ("更新 " + DateTime.Now.ToString("HH:mm")) : ("SYNC " + DateTime.Now.ToString("HH:mm")));

            using (var lblFont = new Font(fontUi, 8.2f, FontStyle.Regular, GraphicsUnit.Point))
            using (var valFont = new Font("Segoe UI", 13.5f, FontStyle.Bold, GraphicsUnit.Point))
            using (var subFont = new Font(fontUi, 7.8f, FontStyle.Regular, GraphicsUnit.Point))
            using (var lblBrush = new SolidBrush(Color.FromArgb(0x94, 0xA3, 0xB8)))
            using (var valBrush = new SolidBrush(Color.FromArgb(0xF1, 0xF5, 0xF9)))
            using (var subBrush = new SolidBrush(Color.FromArgb(0x7C, 0x8F, 0xAA)))
            {
                g.DrawString(resetTitle, lblFont, lblBrush, new PointF(143f, 43f));
                g.DrawString(resetVal, valFont, valBrush, new PointF(142f, 59f));
                g.DrawString(subLine, subFont, subBrush, new PointF(143f, 83f));
            }

            // 4. Bottom progress bar (rounded capsule with gradient fill + subtle 25/50/75 ticks)
            var trackRect = new RectangleF(12f, 108f, ScreenWidth - 24f, 15f);
            using (var trackPath = CreateRoundedRect(trackRect, 7.5f))
            using (var trackBrush = new SolidBrush(Color.FromArgb(0x18, 0x23, 0x38)))
            using (var trackBorder = new Pen(Color.FromArgb(75, 0x64, 0x74, 0x8B), 1f))
            {
                g.FillPath(trackBrush, trackPath);
                if (percent > 0)
                {
                    float fillW = Math.Max(14f, trackRect.Width * (percent / 100f));
                    var fillRect = new RectangleF(trackRect.X, trackRect.Y, Math.Min(trackRect.Width, fillW), trackRect.Height);
                    using (var fillPath = CreateRoundedRect(fillRect, 7.5f))
                    using (var fillBrush = new LinearGradientBrush(trackRect, accentPrimary, accentBright, 0f))
                    {
                        g.SetClip(trackPath);
                        g.FillPath(fillBrush, fillPath);
                        g.ResetClip();
                    }
                }
                using (var tickPen = new Pen(Color.FromArgb(70, 0x0A, 0x0F, 0x1C), 1f))
                {
                    for (int q = 1; q <= 3; q++)
                    {
                        float tx = trackRect.X + trackRect.Width * (q / 4f);
                        g.DrawLine(tickPen, tx, trackRect.Y + 2f, tx, trackRect.Bottom - 2f);
                    }
                }
                g.DrawPath(trackBorder, trackPath);
            }
        }
        return bmp;
    }

    public static byte[] EncodeRgb565(Bitmap bmp, string scanOrder)
    {
        bool rowMajor = string.Equals(scanOrder, "row", StringComparison.OrdinalIgnoreCase);
        int w = bmp.Width;
        int h = bmp.Height;
        byte[] data = new byte[w * h * 2];
        int idx = 0;

        if (rowMajor)
        {
            for (int y = 0; y < h; y++)
            {
                for (int x = 0; x < w; x++)
                {
                    Color c = bmp.GetPixel(x, y);
                    ushort rgb565 = (ushort)(((c.R >> 3) << 11) | ((c.G >> 2) << 5) | (c.B >> 3));
                    data[idx++] = (byte)(rgb565 >> 8);
                    data[idx++] = (byte)(rgb565 & 0xFF);
                }
            }
        }
        else
        {
            // Column-major (default in FL Driver v4 jt.cImageDataToScreenData)
            for (int x = 0; x < w; x++)
            {
                for (int y = 0; y < h; y++)
                {
                    Color c = bmp.GetPixel(x, y);
                    ushort rgb565 = (ushort)(((c.R >> 3) << 11) | ((c.G >> 2) << 5) | (c.B >> 3));
                    data[idx++] = (byte)(rgb565 >> 8);
                    data[idx++] = (byte)(rgb565 & 0xFF);
                }
            }
        }
        return data;
    }

    public static string FindCmk75VendorHidPath()
    {
        Guid hidGuid;
        HidD_GetHidGuid(out hidGuid);
        IntPtr devInfo = SetupDiGetClassDevs(ref hidGuid, null, IntPtr.Zero, 0x12);
        if (devInfo == new IntPtr(-1)) return null;
        try
        {
            uint i = 0;
            var ifData = new SP_DEVICE_INTERFACE_DATA { cbSize = Marshal.SizeOf<SP_DEVICE_INTERFACE_DATA>() };
            while (SetupDiEnumDeviceInterfaces(devInfo, IntPtr.Zero, ref hidGuid, i++, ref ifData))
            {
                uint reqSize = 0;
                SetupDiGetDeviceInterfaceDetail(devInfo, ref ifData, IntPtr.Zero, 0, out reqSize, IntPtr.Zero);
                if (reqSize == 0) continue;
                IntPtr detail = Marshal.AllocHGlobal((int)reqSize);
                try
                {
                    Marshal.WriteInt32(detail, IntPtr.Size == 8 ? 8 : 6);
                    if (!SetupDiGetDeviceInterfaceDetail(devInfo, ref ifData, detail, reqSize, out reqSize, IntPtr.Zero))
                        continue;
                    string path = Marshal.PtrToStringUni(IntPtr.Add(detail, 4));
                    IntPtr h = CreateFile(path, 0u, 3u, IntPtr.Zero, 3u, 0, IntPtr.Zero);
                    if (h == new IntPtr(-1)) continue;
                    try
                    {
                        var attrs = new HIDD_ATTRIBUTES { Size = Marshal.SizeOf<HIDD_ATTRIBUTES>() };
                        if (!HidD_GetAttributes(h, ref attrs)) continue;
                        if (attrs.VendorID != VendorId || attrs.ProductID != ProductId) continue;

                        IntPtr pp;
                        if (!HidD_GetPreparsedData(h, out pp)) continue;
                        try
                        {
                            HIDP_CAPS caps;
                            HidP_GetCaps(pp, out caps);
                            if (caps.UsagePage == TargetUsagePage && caps.Usage == TargetUsage && caps.FeatureReportByteLength >= 65)
                            {
                                return path;
                            }
                        }
                        finally { HidD_FreePreparsedData(pp); }
                    }
                    finally { CloseHandle(h); }
                }
                finally { Marshal.FreeHGlobal(detail); }
            }
        }
        finally { SetupDiDestroyDeviceInfoList(devInfo); }
        return null;
    }

    public static bool CanOpenExclusive(string path)
    {
        IntPtr h = CreateFile(path, 0xC0000000u, 0u, IntPtr.Zero, 3u, 0, IntPtr.Zero);
        if (h == new IntPtr(-1)) return false;
        CloseHandle(h);
        return true;
    }

    private static void ApplyBit7Checksum(byte[] report65)
    {
        int sum = 0;
        for (int k = 1; k <= 7; k++) sum += report65[k];
        report65[8] = (byte)(255 - (sum & 0xFF));
    }

    public static string ProbeDeviceInfo(string path, out uint deviceId, out int ledMode)
    {
        deviceId = 0;
        ledMode = -1;
        IntPtr h = CreateFile(path, 0xC0000000u, 3u, IntPtr.Zero, 3u, 0, IntPtr.Zero);
        if (h == new IntPtr(-1)) return "Failed to open HID device (Win32 error " + Marshal.GetLastWin32Error() + ")";
        try
        {
            for (int attempt = 0; attempt < 8; attempt++)
            {
                byte[] req = new byte[65];
                req[0] = 0;
                req[1] = CmdGetDeviceId;
                ApplyBit7Checksum(req);
                if (HidD_SetFeature(h, req, 65))
                {
                    Thread.Sleep(12);
                    byte[] resp = new byte[65];
                    if (HidD_GetFeature(h, resp, 65) && resp[1] == CmdGetDeviceId)
                    {
                        deviceId = BitConverter.ToUInt32(resp, 2);
                        break;
                    }
                }
                Thread.Sleep(25);
            }

            for (int attempt = 0; attempt < 6; attempt++)
            {
                byte[] req = new byte[65];
                req[0] = 0;
                req[1] = CmdGetLedParam;
                ApplyBit7Checksum(req);
                if (HidD_SetFeature(h, req, 65))
                {
                    Thread.Sleep(12);
                    byte[] resp = new byte[65];
                    if (HidD_GetFeature(h, resp, 65) && resp[1] == CmdGetLedParam)
                    {
                        ledMode = resp[2];
                        break;
                    }
                }
                Thread.Sleep(25);
            }
            return null;
        }
        finally { CloseHandle(h); }
    }

    public static void PushStaticImage(string path, int layerOneBased, byte[] rgb565Data, int width, int height, int packetDelayMs)
    {
        if (layerOneBased < 1 || layerOneBased > 5)
            throw new ArgumentOutOfRangeException("layerOneBased", "Layer must be 1..5.");

        byte layerIndex = (byte)(layerOneBased - 1);
        int dataLen = rgb565Data.Length;
        int totalPackets = (dataLen + 55) / 56;

        // Try exclusive handle first for contention-free transfer; fall back to shared handle.
        IntPtr h = CreateFile(path, 0xC0000000u, 0u, IntPtr.Zero, 3u, 0, IntPtr.Zero);
        bool isExclusive = (h != new IntPtr(-1));
        if (!isExclusive)
        {
            h = CreateFile(path, 0xC0000000u, 3u, IntPtr.Zero, 3u, 0, IntPtr.Zero);
        }
        if (h == new IntPtr(-1))
        {
            throw new InvalidOperationException("Cannot open CMK75 HID interface. Win32 error: " + Marshal.GetLastWin32Error());
        }

        Console.WriteLine("HID handle opened (" + (isExclusive ? "exclusive" : "shared") + "). Starting 0xA5 handshake for Layer " + layerOneBased + "...");
        try
        {
            // Step 1: 0xA5 FEA_CMD_GETTFTLCDDATA handshake (prepare flash slot & dimensions)
            byte[] hs = new byte[65];
            hs[0] = 0; // Report ID
            hs[1] = CmdGetTftLcdData;
            hs[2] = layerIndex;               // currentFrame (0..4)
            hs[3] = 1;                        // frameNum = 1 (static image)
            hs[4] = 0;                        // frameDelay = 0
            hs[5] = (byte)(dataLen & 0xFF);
            hs[6] = (byte)((dataLen >> 8) & 0xFF);
            hs[7] = 0;
            ApplyBit7Checksum(hs);
            hs[9]  = 0;                       // left low
            hs[10] = 0;                       // top low
            hs[11] = (byte)(width & 0xFF);    // right low (240)
            hs[12] = (byte)(height & 0xFF);   // bottom low (135)
            hs[13] = 0;                       // left high
            hs[14] = 0;                       // top high
            hs[15] = (byte)(width >> 8);      // right high
            hs[16] = (byte)(height >> 8);     // bottom high
            hs[17] = (byte)((dataLen >> 16) & 0xFF);
            hs[18] = (byte)((dataLen >> 24) & 0xFF);
            hs[19] = 0;                       // gifLayer = 0

            bool ready = false;
            for (int attempt = 1; attempt <= 15; attempt++)
            {
                Thread.Sleep(10);
                if (!HidD_SetFeature(h, hs, 65))
                {
                    throw new InvalidOperationException("HidD_SetFeature(0xA5) failed. Win32 error: " + Marshal.GetLastWin32Error());
                }
                Thread.Sleep(100);
                byte[] resp = new byte[65];
                if (HidD_GetFeature(h, resp, 65))
                {
                    if (resp[1] == CmdGetTftLcdData && resp[2] == 1)
                    {
                        ready = true;
                        break;
                    }
                    Console.WriteLine(string.Format("  Handshake attempt {0}/15: resp[0..3]={1:X2}-{2:X2}-{3:X2}-{4:X2}",
                        attempt, resp[1], resp[2], resp[3], resp[4]));
                }
                Thread.Sleep(100);
            }

            if (!ready)
            {
                throw new TimeoutException("CMK75 did not acknowledge 0xA5 screen upload handshake (resp[1]!=1). Check that FL Driver / rhythm_service is not blocking the HID bus.");
            }

            Thread.Sleep(100);
            Console.WriteLine(string.Format("Handshake OK! Streaming {0} packets ({1} bytes) to Layer {2}...", totalPackets, dataLen, layerOneBased));

            // Step 2: 0x25 FEA_CMD_SETTFTLCDDATA chunked transfer (56 bytes per packet)
            byte[] pkt = new byte[65];
            for (int p = 0; p < totalPackets; p++)
            {
                Array.Clear(pkt, 0, 65);
                int offset = p * 56;
                int chunkLen = Math.Min(56, dataLen - offset);

                pkt[0] = 0; // Report ID
                pkt[1] = CmdSetTftLcdData;
                pkt[2] = layerIndex;
                pkt[3] = 1; // frameNum
                pkt[4] = 0; // frameDelay
                pkt[5] = (byte)(p & 0xFF);
                pkt[6] = (byte)((p >> 8) & 0xFF);
                pkt[7] = (byte)chunkLen;
                ApplyBit7Checksum(pkt);

                Array.Copy(rgb565Data, offset, pkt, 9, chunkLen);

                Thread.Sleep(packetDelayMs);
                if (!HidD_SetFeature(h, pkt, 65))
                {
                    throw new InvalidOperationException(string.Format("HidD_SetFeature(0x25) failed at packet {0}/{1}. Win32 error: {2}",
                        p + 1, totalPackets, Marshal.GetLastWin32Error()));
                }

                if ((p + 1) % 200 == 0 || p + 1 == totalPackets)
                {
                    int pct = (int)Math.Round(((p + 1) * 100.0) / totalPackets);
                    Console.WriteLine(string.Format("  Progress: {0}/{1} packets ({2}%)", p + 1, totalPackets, pct));
                }
            }
            Console.WriteLine("Upload complete!");
        }
        finally
        {
            CloseHandle(h);
        }
    }
}
"@
}

$bmp = [Cmk75ScreenTool]::RenderSingleSourceCard($Percent, $Source, $Window, $Reset, $Secondary, $Lang)
try {
    $bmp.Save($PreviewPath, [System.Drawing.Imaging.ImageFormat]::Png)
    $rgb565 = [Cmk75ScreenTool]::EncodeRgb565($bmp, $ScanOrder)
    Write-Host "Rendered 240x135 preview: $PreviewPath ($($rgb565.Length) RGB565 bytes, scan=$ScanOrder)"

    if ($PreviewOnly -and -not $Push) {
        return
    }

    $hidPath = [Cmk75ScreenTool]::FindCmk75VendorHidPath()
    if ([string]::IsNullOrWhiteSpace($hidPath)) {
        throw 'FL-ESPORTS CMK75 (VID 0x3151, PID 0x4015, UsagePage 0xFFFF, Usage 0x0002) was not found. Make sure it is connected via USB cable.'
    }
    Write-Host "Found CMK75 HID interface: $hidPath"

    $rhythmRunning = @(Get-Process -Name 'rhythm_service' -ErrorAction SilentlyContinue).Count -gt 0
    $exclusiveOk = [Cmk75ScreenTool]::CanOpenExclusive($hidPath)

    [uint32]$devId = 0
    [int]$ledMode = -1
    $probeErr = [Cmk75ScreenTool]::ProbeDeviceInfo($hidPath, [ref]$devId, [ref]$ledMode)
    if ($probeErr) {
        Write-Warning $probeErr
    } else {
        Write-Host "Device probe: DeviceID=$devId (expected 3411 for CMK75), LedMode=$ledMode, ExclusiveAvailable=$exclusiveOk"
    }

    if (($rhythmRunning -and ($ledMode -eq 22 -or $ledMode -eq 20 -or $ledMode -eq 21 -or $ledMode -eq -1)) -and -not $Force) {
        throw @"
Detected active HID contention: rhythm_service.exe is running while keyboard LED mode is music/screen sync (LedMode=$ledMode).
Concurrent HID packets from rhythm_service.exe will interrupt the 1158-packet screen image upload.
Please either:
  1) Switch keyboard LED effect in F. L Driver v4 away from Music Rhythm (e.g. Wave / AlwaysOn / Off), OR
  2) Temporarily exit F. L Driver v4 (including system tray) before pushing,
  3) Or re-run with -Force to attempt upload anyway.
"@
    }

    [Cmk75ScreenTool]::PushStaticImage($hidPath, $Layer, $rgb565, 240, 135, $PacketDelayMs)
}
finally {
    $bmp.Dispose()
}
