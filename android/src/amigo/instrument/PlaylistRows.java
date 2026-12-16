package amigo.instrument;

import android.content.Context;
import android.content.ClipData;
import android.view.*;
import android.widget.*;
import android.text.TextUtils;

/** ListView가 화면에 보이는 행만 만들고 재사용한다. */
final class PlaylistRows extends BaseAdapter {
    interface Actions { void play(PlayerQueue.Entry entry); void remove(PlayerQueue.Entry entry); }
    private final Context context;
    private final PlayerQueue queue;
    private final Actions actions;
    PlaylistRows(Context context, PlayerQueue queue, Actions actions) {
        this.context=context; this.queue=queue; this.actions=actions;
    }
    public int getCount() { return queue.entries.size(); }
    public PlayerQueue.Entry getItem(int position) { return queue.entries.get(position); }
    public long getItemId(int position) { return position; }
    private TextView cell(LinearLayout row, float weight) {
        TextView label = new TextView(context);
        label.setTextColor(0xffdbe7e8);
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
            row.setLayoutParams(new AbsListView.LayoutParams(-1, Math.round(40 * context.getResources().getDisplayMetrics().density)));
            for (float width : new float[]{0.42f,2.6f,2.3f,1.05f,1.3f,0.55f}) cell(row,width);
        }
        PlayerQueue.Entry e = getItem(index);
        View.OnClickListener play = v -> actions.play(e);
        View.OnLongClickListener reorder = v -> queue.entries.size() > 1
                && parent.startDragAndDrop(ClipData.newPlainText("", e.name),
                    new View.DragShadowBuilder(v), e, 0);
        String time = e.seconds < 0 ? "—" : PlayerActivity.time(e.seconds);
        String size = e.bytes < 0 ? "—" : android.text.format.Formatter.formatShortFileSize(context,e.bytes);
        String[] cells = {e.warning != null ? "⚠" : e == queue.current ? "▶" : "", e.name, e.title, time, size, "−"};
        for (int i = 0; i < cells.length; i++) {
            TextView v = (TextView)row.getChildAt(i);
            v.setText(cells[i]);
            String tip = i == 0 ? e.warning : i == 5 ? "목록에서 제거" : cells[i];
            v.setContentDescription(tip);
            v.setTooltipText(tip);
            // 툴팁이 있는 셀은 자체적으로 터치를 받으므로 행과 같은 재생 동작을 연결한다.
            v.setOnClickListener(i == 5 ? view -> actions.remove(e) : play);
            boolean canReorder = i != 5 && (i != 0 || e.warning == null);
            v.setOnLongClickListener(canReorder ? reorder : null);
            v.setLongClickable(canReorder);
        }
        row.setBackgroundColor(e == queue.current ? 0xff244843 : 0xff18212a);
        row.setOnClickListener(play);
        row.setOnLongClickListener(reorder);
        return row;
    }
}
