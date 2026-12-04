<!-- One icon set for the whole app: Lucide (ISC), drawn with the app's own stroke. -->
<script lang="ts" module>
  import {
    MessageCircle, Archive, Settings, Paperclip, Globe, Gauge, ArrowUp, Square, Check, X, File, Image,
    ChevronRight, ChevronLeft, ChevronDown, Lightbulb, Pin, Search, RefreshCw, Pencil, GitBranch, Download, Copy, Eye, Wrench,
    Sparkle, Clock, Trash2, Hand, ShieldCheck, TriangleAlert, PanelRight, PanelRightOpen, PanelRightClose, Ellipsis, Plus, Link, FileText, BookOpen,
    User, WandSparkles, KeyRound, Cpu, Droplets, Wallet, SunMoon, Brain, Radar, ChartColumn, Orbit, Users, Library, Folder, GalleryVerticalEnd, FolderInput, SquarePen, ListFilter,
    Mic, MicOff, Ear, AudioLines, Moon, BellOff, AppWindow, EyeOff,
  } from "@lucide/svelte";
  const icons = {
    chat: MessageCircle, filter: ListFilter, memory: Archive, settings: Settings, attach: Paperclip, globe: Globe, dial: Gauge,
    up: ArrowUp, stop: Square, check: Check, x: X, file: File, image: Image, chevron: ChevronRight,
    down: ChevronDown, pin: Pin, search: Search, retry: RefreshCw, edit: Pencil, branch: GitBranch,
    download: Download, copy: Copy, eye: Eye, tools: Wrench, spark: Sparkle, clock: Clock, clear: Trash2,
    hand: Hand, shield: ShieldCheck, alert: TriangleAlert, panel: PanelRight, side: PanelRightOpen, "side-close": PanelRightClose, more: Ellipsis, plus: Plus, link: Link,
    output: FileText, sources: BookOpen, right: ChevronRight, left: ChevronLeft, think: Lightbulb,
    user: User, wand: WandSparkles, key: KeyRound, cpu: Cpu, falls: Droplets, wallet: Wallet, theme: SunMoon, brain: Brain, radar: Radar, chart: ChartColumn, orbit: Orbit, move: FolderInput, mic: Mic, "mic-off": MicOff, ear: Ear, wake: AudioLines, moon: Moon, "bell-off": BellOff, window: AppWindow, hide: EyeOff, people: Users, library: Library, folder: Folder, made: GalleryVerticalEnd, compose: SquarePen,
  } as const;
  export type IconName = keyof typeof icons;
</script>

<script lang="ts">
  let { name, size = 18 }: { name: IconName; size?: number } = $props();
  const Glyph = $derived(icons[name]);
</script>

<Glyph class="icon" {size} aria-hidden="true" />
