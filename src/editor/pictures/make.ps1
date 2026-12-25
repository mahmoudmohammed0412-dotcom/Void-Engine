# Makes the pictures of the engine from single frames of its video:
#   splash.video  the loading screen: JPEG pictures, each one after its size in 4 bytes
#   title.jpg     the picture of the start window
#   icon.res      the logo of the programs
# frames: a folder with the pictures of the video in order. title and ring: two large frames.
param([string]$frames, [string]$title, [string]$ring, [string]$out, [string]$preview)
$ErrorActionPreference = 'Stop'
Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition @'
using System; using System.Collections.Generic; using System.Drawing; using System.Drawing.Drawing2D;
using System.Drawing.Imaging; using System.IO; using System.Linq;
public static class Maker {
    static Bitmap Scaled(Image from, Rectangle part, int w, int h) {
        var result = new Bitmap(w, h, PixelFormat.Format32bppArgb);
        using (var g = Graphics.FromImage(result)) {
            g.InterpolationMode = InterpolationMode.HighQualityBicubic;
            g.PixelOffsetMode = PixelOffsetMode.HighQuality;
            using (var a = new ImageAttributes()) {
                a.SetWrapMode(WrapMode.TileFlipXY);
                g.DrawImage(from, new Rectangle(0, 0, w, h), part.X, part.Y, part.Width, part.Height, GraphicsUnit.Pixel, a);
            }
        }
        return result;
    }
    static byte[] Jpeg(Bitmap b, long quality) {
        var codec = ImageCodecInfo.GetImageEncoders().First(c => c.MimeType == "image/jpeg");
        var p = new EncoderParameters(1); p.Param[0] = new EncoderParameter(System.Drawing.Imaging.Encoder.Quality, quality);
        using (var plain = b.Clone(new Rectangle(0, 0, b.Width, b.Height), PixelFormat.Format24bppRgb))
        using (var m = new MemoryStream()) { plain.Save(m, codec, p); return m.ToArray(); }
    }
    public static void Video(string folder, string file) {
        using (var w = new BinaryWriter(File.Create(file)))
            foreach (var name in Directory.GetFiles(folder).OrderBy(n => n))
                using (var i = Image.FromFile(name)) using (var b = Scaled(i, new Rectangle(0, 0, i.Width, i.Height), 800, 450)) {
                    var data = Jpeg(b, 82); w.Write(data.Length); w.Write(data);
                }
    }
    public static void Title(string from, string file) {
        using (var i = Image.FromFile(from)) using (var b = Scaled(i, new Rectangle(60, 320, 1800, 440), 900, 220)) File.WriteAllBytes(file, Jpeg(b, 92));
    }
    static double Smooth(double a, double b, double x) { x = Math.Max(0, Math.Min(1, (x - a) / (b - a))); return x * x * (3 - 2 * x); }
    /// The V in front of the ring of fire. Everything else is clear.
    static Bitmap Logo(string title, string ring, int size, bool simple) {
        const int S = 512;
        var logo = new Bitmap(S, S, PixelFormat.Format32bppArgb);
        // only the V: the O starts at 318
        const int X = 150, Y = 440, W = 168, H = 192;
        using (var t = Image.FromFile(title)) using (var r = Image.FromFile(ring))
        using (var fire = Scaled(r, new Rectangle(960 - 500, 540 - 500, 1000, 1000), S, S)) {
            int vh = (int)(S * (simple ? 0.80 : 0.66)), vw = vh * W / H;
            using (var v = Scaled(t, new Rectangle(X, Y, W, H), vw, vh)) {
                int left = (S - vw) / 2, top = (S - vh) / 2 + S / 50;
                var mask = new double[S, S];
                for (int y = 0; y < vh; y++) for (int x = 0; x < vw; x++) mask[left + x, top + y] = Smooth(185, 235, v.GetPixel(x, y).G);
                for (int y = 0; y < S; y++) for (int x = 0; x < S; x++) {
                    double dx = x - S / 2.0, dy = y - S / 2.0, d = Math.Sqrt(dx * dx + dy * dy) / S;
                    var f = fire.GetPixel(x, y);
                    double light = Math.Max(f.R, Math.Max(f.G, f.B)) / 255.0;
                    // dark inside the ring, and only the light of the fire outside of it
                    double inside = 1 - Smooth(0.43, 0.455, d);
                    double a = Math.Max(inside, light * (1 - Smooth(0.47, 0.5, d)));
                    double R = a > 0 ? Math.Min(255, f.R / Math.Max(a, light)) : 0, G = a > 0 ? Math.Min(255, f.G / Math.Max(a, light)) : 0, B = a > 0 ? Math.Min(255, f.B / Math.Max(a, light)) : 0;
                    if (inside > 0.5) { R = f.R; G = f.G; B = f.B; }
                    // a dark edge around the V
                    double near = 0;
                    int e = S / 40;
                    for (int k = 0; k < 16 && near < 1; k++) {
                        int nx = x + (int)(Math.Cos(k * Math.PI / 8) * e), ny = y + (int)(Math.Sin(k * Math.PI / 8) * e);
                        if (nx >= 0 && ny >= 0 && nx < S && ny < S) near = Math.Max(near, mask[nx, ny]);
                    }
                    R *= 1 - near * 0.85; G *= 1 - near * 0.85; B *= 1 - near * 0.85; a = Math.Max(a, near);
                    double m = mask[x, y];
                    logo.SetPixel(x, y, Color.FromArgb((int)(255 * Math.Max(a, m)), (int)(R + (255 - R) * m), (int)(G + (255 - G) * m), (int)(B + (255 - B) * m)));
                }
            }
        }
        using (logo) return Scaled(logo, new Rectangle(0, 0, S, S), size, size);
    }
    static byte[] Png(Bitmap b) { using (var m = new MemoryStream()) { b.Save(m, ImageFormat.Png); return m.ToArray(); } }
    static byte[] Dib(Bitmap b) {
        int n = b.Width; var m = new MemoryStream(); var w = new BinaryWriter(m);
        w.Write(40); w.Write(n); w.Write(n * 2); w.Write((short)1); w.Write((short)32); for (int i = 0; i < 6; i++) w.Write(0);
        for (int y = n - 1; y >= 0; y--) for (int x = 0; x < n; x++) w.Write(b.GetPixel(x, y).ToArgb());
        w.Write(new byte[(n + 31) / 32 * 4 * n]); return m.ToArray();
    }
    static void Resource(BinaryWriter w, byte[] data, int type, object name, short flags) {
        var head = new MemoryStream(); var h = new BinaryWriter(head);
        h.Write((short)-1); h.Write((short)type);
        if (name is string) { foreach (char c in (string)name + "\0") h.Write((short)c); } else { h.Write((short)-1); h.Write(Convert.ToInt16(name)); }
        while (head.Length % 4 != 0) h.Write((byte)0);
        h.Write(0); h.Write(flags); h.Write((short)0x409); h.Write(0); h.Write(0);
        w.Write(data.Length); w.Write((int)head.Length + 8); w.Write(head.ToArray()); w.Write(data);
        while (w.BaseStream.Position % 4 != 0) w.Write((byte)0);
    }
    public static void Icon(string title, string ring, string file, string preview) {
        var sizes = new[] { 256, 128, 64, 48, 32, 24, 16 };
        var show = new Bitmap(620, 256); var g = Graphics.FromImage(show); g.Clear(Color.FromArgb(70, 72, 78)); int at = 0;
        using (var w = new BinaryWriter(File.Create(file))) {
            w.Write(0); w.Write(32); w.Write(0x0000FFFF); w.Write(0x0000FFFF); for (int i = 0; i < 4; i++) w.Write(0);
            var group = new MemoryStream(); var t = new BinaryWriter(group);
            t.Write((short)0); t.Write((short)1); t.Write((short)sizes.Length);
            for (int i = 0; i < sizes.Length; i++) using (var b = Logo(title, ring, sizes[i], sizes[i] <= 48)) {
                int n = sizes[i]; var data = n == 256 ? Png(b) : Dib(b);
                Resource(w, data, 3, i + 1, 0x1010);
                t.Write((byte)n); t.Write((byte)n); t.Write((short)0); t.Write((short)1); t.Write((short)32); t.Write(data.Length); t.Write((short)(i + 1));
                g.DrawImage(b, at, 0, n, n); at += n + 6;
            }
            Resource(w, group.ToArray(), 14, "GLFW_ICON", 0x1030);
        }
        if (preview != "") show.Save(preview);
    }
}
'@
[Maker]::Video($frames, "$out\splash.video")
[Maker]::Title($title, "$out\title.jpg")
[Maker]::Icon($title, $ring, "$out\icon.res", $preview)
