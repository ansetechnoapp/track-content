export async function startDevelopmentRuntime({
  startApp,
  inspectServices,
  startServices,
  isStopping,
}) {
  if (isStopping()) return;

  try {
    const services = await inspectServices();
    // Do not create children after shutdown has collected the owned processes.
    if (isStopping()) return;
    await startServices(services);
    if (isStopping()) return;
    startApp();
  } catch (error) {
    if (isStopping()) return;
    throw error;
  }
}
