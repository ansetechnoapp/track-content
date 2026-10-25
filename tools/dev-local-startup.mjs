// Keep the web interface independent of optional media-service discovery in
// Desktop. The terminal workflow still waits for its required services.
export async function startDevelopmentRuntime({
  desktopManaged,
  startApp,
  inspectServices,
  startServices,
  isStopping,
  onOptionalError,
}) {
  if (isStopping()) return;
  if (desktopManaged) startApp();

  try {
    const services = await inspectServices();
    // A shutdown can finish while the health probes are still pending. Never
    // create children after the supervisor has collected its owned processes.
    if (isStopping()) return;
    await startServices(services);
  } catch (error) {
    if (isStopping()) return;
    if (!desktopManaged) throw error;
    onOptionalError(error);
    return;
  }

  if (!desktopManaged && !isStopping()) startApp();
}
