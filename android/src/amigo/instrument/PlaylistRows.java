package amigo.instrument;


import android.content.ClipData;
import android.view.*;
import android.widget.*;
import android.text.TextUtils;

/** ListView가 화면에 보이는 행만 만들고 재사용한다. */
final class PlaylistRows extends BaseAdapter {
    interface Actions { void play(PlayerQueue.Entry entry); void remove(PlayerQueue.Entry entry); }
    private final PlayerActivity context;
    private final PlayerQueue queue;
    private final Actions actions;
    PlaylistRows(PlayerActivity context, PlayerQueue queue, Actions actions) {
        this.context=context; this.queue=queue; this.actions=actions;
    }
    public int getCount() { return queue.entries.size(); }
    public PlayerQueue.Entry getItem(int position) { return queue.entries.get(position); }
    public long getItemId(int position) { return position; }
    private TextView cell(LinearLayout row, float weight) {
        TextView label = new TextView(context);

        label.setTextSize(12);
        label.setGravity(Gravity.CENTER_VERTICAL);
        label.setSingleLine();
        label.setEllipsize(TextUtils.TruncateAt.END);
        row.addView(label,new LinearLayout.LayoutParams(0,-1,weight));
        return label;
    }
    public View getView(int index, View convert, ViewGroup parent) {
        LinearLayout row = (LinearLayout) convert;
        if (row == null) {
            row = new LinearLayout(context);
            row.setLayoutParams(new AbsListView.LayoutParams(-1, Math.round(64 * context.getResources().getDisplayMetrics().density)));
            cell(row, 0.65f);
            cell(row, 5f).setSingleLine(false);
            cell(row, 2f).setSingleLine(false);
            cell(row, 1.3f).setTextSize(20);
        }
        PlayerQueue.Entry e = getItem(index);
        View.OnClickListener play = v -> actions.play(e);
        View.OnLongClickListener reorder = v -> queue.entries.size() > 1
                && parent.startDragAndDrop(ClipData.newPlainText("", e.name),
                    new View.DragShadowBuilder(v), e, 0);
        String time = e.seconds < 0 ? "—" : PlayerActivity.time(e.seconds);
        String size = e.bytes < 0 ? "—" : android.text.format.Formatter.formatShortFileSize(context,e.bytes);
        String title = e.title == null || e.title.trim().isEmpty() ? e.name : e.title;
        String[] cells = {e.warning != null ? "⚠" : e == queue.current ? "▶" : "", title, time, "−"};
        StudioTheme tone = context.tone;
        for (int i = 0; i < cells.length; i++) {
            TextView v = (TextView)row.getChildAt(i);
            v.setTextColor(i == 0 ? tone.accent : tone.text);
            v.setGravity(Gravity.CENTER_VERTICAL | (i == 1 ? Gravity.START : i == 2 ? Gravity.END : Gravity.CENTER));
            if (i == 1 || i == 2) {
                v.setMaxLines(2);
                v.setTextSize(i == 1 ? 15 : 13);
                String second = i == 1 ? e.name : size;
                android.text.TextPaint pen = v.getPaint();
                int space = Math.max(1,Math.round(parent.getWidth() * (i == 1 ? .55f : .22f)));
                String first = TextUtils.ellipsize(cells[i],pen,space,TextUtils.TruncateAt.END).toString();
                android.text.SpannableString lines = new android.text.SpannableString(first+"\n"+
                    TextUtils.ellipsize(second,pen,space,TextUtils.TruncateAt.END));
                lines.setSpan(new android.text.style.ForegroundColorSpan(tone.muted),first.length()+1,lines.length(),0);
                lines.setSpan(new android.text.style.RelativeSizeSpan(.85f),first.length()+1,lines.length(),0);
                v.setText(lines);
                cells[i] += " · " + second;
            } else v.setText(cells[i]);
            String tip = i == 0 ? (e.warning == null ? null : Languages.player(context).tr(e.warning)) : i == 3 ? Languages.player(context).tr("목록에서 제거") : cells[i];
            v.setContentDescription(tip);
            v.setTooltipText(tip);
            // 툴팁이 있는 셀은 자체적으로 터치를 받으므로 행과 같은 재생 동작을 연결한다.
            v.setOnClickListener(i == 3 ? view -> actions.remove(e) : play);
            boolean canReorder = i != 3 && (i != 0 || e.warning == null);
            v.setOnLongClickListener(canReorder ? reorder : null);
            v.setLongClickable(canReorder);
        }
        row.setBackgroundColor(e == queue.current ? tone.selected : tone.surface);
        row.setOnClickListener(play);
        row.setOnLongClickListener(reorder);
        return row;
    }
}
