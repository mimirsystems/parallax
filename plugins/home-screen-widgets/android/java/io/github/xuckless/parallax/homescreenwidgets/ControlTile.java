// Parallax's own; no code is ported.
package io.github.xuckless.parallax.homescreenwidgets;

import android.app.PendingIntent;
import android.content.Intent;
import android.os.Build;
import android.service.quicksettings.Tile;
import android.service.quicksettings.TileService;

import io.github.xuckless.parallax.ossurfaces.SurfacePress;

/**
 * A quick-settings tile for one `[[controls]]` entry of parallax.toml. cargo parallax subclasses it once per control
 * (its id, action and whether it opens the app) and declares each as a service; a press runs the action in the app
 * (parallax-os-surfaces' SurfacePress), without a window unless the control opens the app.
 */
public abstract class ControlTile extends TileService {
    protected abstract String id();

    protected abstract String action();

    protected abstract boolean opensApp();

    @Override
    public void onStartListening() {
        Tile tile = getQsTile();
        if (tile == null) return;
        tile.setState(Tile.STATE_ACTIVE);
        tile.updateTile();
    }

    @Override
    public void onClick() {
        SurfacePress.send(this, id(), action(), "");
        if (!opensApp()) return;
        Intent launch = getPackageManager().getLaunchIntentForPackage(getPackageName());
        if (launch == null) return;
        launch.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        if (Build.VERSION.SDK_INT >= 34) {
            startActivityAndCollapse(PendingIntent.getActivity(this, 0, launch, PendingIntent.FLAG_IMMUTABLE));
        } else {
            startActivityAndCollapse(launch);
        }
    }
}
