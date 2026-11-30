import Head from "next/head";
import { useRouter } from "next/router";
import { useEffect, useState } from "react";

import { Loader } from "@self-study/ui/Loader";

import { TutorSessionSection } from "@/sections/TutorSessionSection";

export default function TutorPage() {
  const router = useRouter();
  const [mounted, setMounted] = useState(false);
  const id = typeof router.query.id === "string" ? router.query.id : "";

  useEffect(() => {
    setMounted(true);
  }, []);

  return (
    <>
      <Head>
        <title>Tutor · Self Study</title>
      </Head>
      {!mounted || !router.isReady ? <Loader label="Loading tutor" /> : <TutorSessionSection sessionId={id} />}
    </>
  );
}
