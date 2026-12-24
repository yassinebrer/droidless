package dev.droidless.splitter;
import android.app.Activity;
import android.os.Bundle;
import android.widget.TextView;
import java.util.Locale;

public final class SplitActivity extends Activity {
    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        int cents = getIntent().getIntExtra("cents", 3750);
        int count = getIntent().getIntExtra("people", 3);
        String share = String.format(Locale.US, "%s $%.2f", getString(R.string.share), cents / 100.0 / count);
        System.out.println(share);
        TextView label = new TextView(this);
        label.setText(share);
        label.setTextSize(24);
        label.setPadding(24, 64, 24, 24);
        setContentView(label);
    }
}
